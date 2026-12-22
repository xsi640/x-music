use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    time::Duration,
};

use gpui::{
    AppContext as _, Context, Entity, FocusHandle, Focusable as _, KeyDownEvent, Modifiers,
    PathPromptOptions, Render, ScrollHandle, SharedString, Subscription, Task, WeakFocusHandle,
    Window, actions, div, prelude::*, px,
};
use x_music_core::{
    AppState, AudioFormat, CoverId, LyricLine, Playlist, PlaylistId, RepeatMode, Route, SearchFilter,
    SearchResults, ThemeId, Track, TrackId,
};
use x_music_engine::{
    LibraryTrack as EngineLibraryTrack, MediaFormat, PlaybackEngine, PlaybackState, PlayerEvent,
    ScanOptions, ScanReport, TrackLyrics,
};
use x_music_i18n::{
    Locale, MessageKey, Region, format_media_duration, format_relative_days, format_total_duration,
    tr, trf,
};

use crate::{
    a11y::{FocusKey, FocusRegistry},
    components,
    responsive::{Breakpoint, LayoutMetrics, default_lyrics_open, layout_for_size},
    storage::{self, AutoSaveOutcome, LoadStatus, PersistenceManager},
    text_input::{InputStyle, TextInput},
    theme::Theme,
};

pub const TOAST_DURATION_MS: u16 = 4_000;
const TICK_INTERVAL_MS: u64 = 250;

actions!(
    xmusic,
    [
        TogglePlayback,
        NextTrack,
        PreviousTrack,
        ToggleMute,
        ToggleLyrics,
        ToggleQueue,
        OpenSearch,
        CreatePlaylist,
        OpenSettings,
        GoBack,
        GoForward,
        SeekForward,
        SeekBackward,
        CloseModal,
        SubmitModal,
    ]
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryFilter {
    All,
    Downloaded,
    HiRes,
}

impl LibraryFilter {
    pub const ALL: [Self; 3] = [Self::All, Self::Downloaded, Self::HiRes];

    pub const fn message_key(self) -> MessageKey {
        match self {
            Self::All => MessageKey::LibraryFilterAll,
            Self::Downloaded => MessageKey::LibraryFilterDownloaded,
            Self::HiRes => MessageKey::LibraryFilterHiRes,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    pub text: String,
    pub remaining_ms: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ModalFocusKey {
    CreateContainer,
    CreateClose,
    CreateName,
    CreateDesc,
    CreateFilter,
    CreateRemove(TrackId),
    CreateCandidate(TrackId),
    CreateCancel,
    CreateSubmit,
    AddContainer,
    AddClose,
    AddName,
    AddSubmit,
    AddPlaylist(PlaylistId),
}

fn next_modal_focus_index(current: Option<usize>, len: usize, backwards: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match current {
        Some(index) if index < len => {
            if backwards {
                (index + len - 1) % len
            } else {
                (index + 1) % len
            }
        }
        _ => {
            if backwards {
                len - 1
            } else {
                0
            }
        }
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListFocusMove {
    Previous,
    Next,
    First,
    Last,
}

pub(crate) fn list_focus_move_for_key(
    key: &str,
    modifiers: &Modifiers,
) -> Option<ListFocusMove> {
    if modifiers.modified() {
        return None;
    }
    match key {
        "up" => Some(ListFocusMove::Previous),
        "down" => Some(ListFocusMove::Next),
        "home" => Some(ListFocusMove::First),
        "end" => Some(ListFocusMove::Last),
        _ => None,
    }
}

pub(crate) fn list_focus_target(
    current: Option<usize>,
    len: usize,
    movement: ListFocusMove,
) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match movement {
        ListFocusMove::First => 0,
        ListFocusMove::Last => len - 1,
        ListFocusMove::Previous => match current {
            Some(index) if index < len => (index + len - 1) % len,
            _ => len - 1,
        },
        ListFocusMove::Next => match current {
            Some(index) if index < len => (index + 1) % len,
            _ => 0,
        },
    })
}

fn queue_focus_blocked_by_lyrics(lyrics_as_drawer: bool, lyrics_open: bool) -> bool {
    lyrics_as_drawer && lyrics_open
}

fn should_restore_queue_focus(
    queue_open: bool,
    modal_open: bool,
    lyrics_drawer_open: bool,
    target_rendered: bool,
) -> bool {
    !queue_open && !modal_open && !lyrics_drawer_open && target_rendered
}

struct ScanOutcome {
    roots: Vec<String>,
    report: ScanReport,
}

pub struct XMusicApp {
    pub state: AppState,
    pub width: f32,
    pub height: f32,
    pub theme: Theme,
    pub locale: Locale,
    pub search_input: Entity<TextInput>,
    pub create_name_input: Entity<TextInput>,
    pub create_desc_input: Entity<TextInput>,
    pub create_filter_input: Entity<TextInput>,
    pub add_playlist_name_input: Entity<TextInput>,
    pub query: String,
    pub create_filter: String,
    create_name_value: String,
    create_description_value: String,
    add_playlist_name_value: String,
    pub lyrics_translation: bool,
    pub lyrics_open: bool,
    pub lyrics_follow: bool,
    pub lyrics_last_active: usize,
    pub seek_dragging: bool,
    pub volume_dragging: bool,
    pub last_volume: f32,
    pub queue_open: bool,
    pub create_open: bool,
    pub add_to_playlist_for: Option<TrackId>,
    pub toast: Option<Toast>,
    pub create_error: Option<MessageKey>,
    pub add_playlist_error: Option<MessageKey>,
    pub selected_create_tracks: Vec<TrackId>,
    pub search_filter: SearchFilter,
    pub library_filter: LibraryFilter,
    pub content_scroll: ScrollHandle,
    pub lyrics_scroll: ScrollHandle,
    pub sidebar_playlists_scroll: ScrollHandle,
    pub queue_scroll: ScrollHandle,
    pub create_scroll: ScrollHandle,
    pub main_focus: FocusHandle,
    pub dock_seek_focus: FocusHandle,
    pub dock_volume_focus: FocusHandle,
    focus_registry: FocusRegistry,
    modal_focus_handles: HashMap<ModalFocusKey, FocusHandle>,
    modal_return_focus: Option<WeakFocusHandle>,
    modal_restore_epoch: u64,
    queue_focus_return_pending: bool,
    queue_focus_restore_epoch: u64,
    persistence: PersistenceManager,
    playback_engine: Option<PlaybackEngine>,
    scan_tx: Sender<ScanOutcome>,
    scan_rx: Receiver<ScanOutcome>,
    pub scanning_local: bool,
    pub _task: Task<()>,
    pub _subscriptions: Vec<Subscription>,
}

impl XMusicApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let loaded = storage::load();
        let load_status = loaded.status;
        let persistence = PersistenceManager::from_load(&loaded);
        let state = loaded.state;
        let playback_engine = PlaybackEngine::new().ok();
        if let Some(engine) = &playback_engine {
            engine.set_volume(state.playback.volume.clamp(0.0, 1.0));
        }
        let (scan_tx, scan_rx) = mpsc::channel();
        let startup_roots = state.library.local_roots.clone();
        let scanning_local = if startup_roots.is_empty() {
            false
        } else {
            spawn_local_scan(normalized_roots(startup_roots), scan_tx.clone())
        };
        let last_volume = if state.playback.volume > 0.001 {
            state.playback.volume
        } else {
            0.5
        };
        let theme = Theme::from_id(state.library.settings.theme);
        let settings = &state.library.settings;
        let locale = settings
            .interface_locale
            .as_deref()
            .and_then(Locale::from_tag)
            .unwrap_or_else(|| {
                if settings.follow_system_locale {
                    Locale::detect_system()
                } else {
                    Locale::default()
                }
            });
        let viewport = window.viewport_size();
        let viewport_width = f32::from(viewport.width);
        let viewport_height = f32::from(viewport.height);
        let width = if viewport_width > 0.0 {
            viewport_width
        } else {
            1_120.0
        };
        let height = if viewport_height > 0.0 {
            viewport_height
        } else {
            720.0
        };
        let metrics = layout_for_size(width, height);
        let input_style = input_style(&theme);
        let create_style = create_input_style(&theme);

        let search_input = cx.new(|cx| {
            TextInput::new(
                tr(locale, MessageKey::TitleSearchPlaceholder),
                input_style.clone(),
                cx,
            )
            .with_accessibility_id("xmusic.search-input")
            .with_aria_label(tr(locale, MessageKey::TitleSearchPlaceholder))
        });
        let create_name_input = cx.new(|cx| {
            TextInput::new(
                tr(locale, MessageKey::CreateNamePlaceholder),
                create_style.clone(),
                cx,
            )
            .with_accessibility_id("xmusic.create-name-input")
            .with_aria_label(tr(locale, MessageKey::CreateNameLabel))
        });
        let create_desc_input = cx.new(|cx| {
            TextInput::new(
                tr(locale, MessageKey::CreateDescriptionPlaceholder),
                create_style.clone(),
                cx,
            )
            .with_accessibility_id("xmusic.create-desc-input")
            .with_aria_label(tr(locale, MessageKey::CreateDescriptionLabel))
        });
        let create_filter_input = cx.new(|cx| {
            TextInput::new(
                tr(locale, MessageKey::CreateSearchTracksPlaceholder),
                input_style.clone(),
                cx,
            )
            .with_accessibility_id("xmusic.create-filter-input")
            .with_aria_label(tr(locale, MessageKey::CreateSelectTracks))
        });
        let add_playlist_name_input = cx.new(|cx| {
            TextInput::new(
                tr(locale, MessageKey::AddPlaylistCreatePlaceholder),
                input_style.clone(),
                cx,
            )
            .with_accessibility_id("xmusic.add-playlist-name-input")
            .with_aria_label(tr(locale, MessageKey::AddPlaylistCreateLabel))
        });

        let search_subscription = cx.observe(&search_input, |this, input, cx| {
            let query = input.read(cx).content().to_string();
            if this.query != query {
                this.query = query;
                cx.notify();
            }
        });
        let create_filter_subscription = cx.observe(&create_filter_input, |this, input, cx| {
            let filter = input.read(cx).content().to_string();
            if this.create_filter != filter {
                this.create_filter = filter;
                cx.notify();
            }
        });
        let create_name_subscription = cx.observe(&create_name_input, |this, input, cx| {
            let value = input.read(cx).content().to_string();
            if this.create_name_value != value {
                this.create_name_value = value;
                if this.create_error.take().is_some() {
                    this.sync_input_error_descriptions(cx);
                }
                cx.notify();
            }
        });
        let create_desc_subscription = cx.observe(&create_desc_input, |this, input, cx| {
            let value = input.read(cx).content().to_string();
            if this.create_description_value != value {
                this.create_description_value = value;
                if this.create_error.take().is_some() {
                    this.sync_input_error_descriptions(cx);
                }
                cx.notify();
            }
        });
        let add_playlist_subscription = cx.observe(&add_playlist_name_input, |this, input, cx| {
            let value = input.read(cx).content().to_string();
            if this.add_playlist_name_value != value {
                this.add_playlist_name_value = value;
                if this.add_playlist_error.take().is_some() {
                    this.sync_input_error_descriptions(cx);
                }
                cx.notify();
            }
        });
        let bounds_subscription = cx.observe_window_bounds(window, |this, window, cx| {
            let viewport = window.viewport_size();
            let width = f32::from(viewport.width);
            let height = f32::from(viewport.height);
            let width_changed = width > 0.0 && (this.width - width).abs() > f32::EPSILON;
            let height_changed = height > 0.0 && (this.height - height).abs() > f32::EPSILON;
            if width_changed {
                this.width = width;
            }
            if height_changed {
                this.height = height;
            }
            if width_changed || height_changed {
                cx.notify();
            }
        });
        let quit_subscription = cx.on_app_quit(|app, _cx| {
            if let Some(engine) = app.playback_engine.as_mut() {
                engine.shutdown();
            }
            app.persistence.flush(&app.state);
            std::future::ready(())
        });

        let startup_toast = match load_status {
            LoadStatus::RestoredDefaults => Some(Toast {
                text: tr(locale, MessageKey::ToastStateReset).to_owned(),
                remaining_ms: TOAST_DURATION_MS,
            }),
            LoadStatus::ReadFailed => Some(Toast {
                text: tr(locale, MessageKey::ToastStateUnreadable).to_owned(),
                remaining_ms: TOAST_DURATION_MS,
            }),
            LoadStatus::Loaded | LoadStatus::FirstRun => None,
        };

        let task = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(TICK_INTERVAL_MS))
                    .await;
                let updated = this.update(cx, |app, cx| {
                    app.tick(TICK_INTERVAL_MS as u32);
                    cx.notify();
                });
                if updated.is_err() {
                    return;
                }
            }
        });

        Self {
            state,
            width,
            height,
            theme,
            locale,
            search_input,
            create_name_input,
            create_desc_input,
            create_filter_input,
            add_playlist_name_input,
            query: String::new(),
            create_filter: String::new(),
            create_name_value: String::new(),
            create_description_value: String::new(),
            add_playlist_name_value: String::new(),
            lyrics_translation: false,
            lyrics_open: default_lyrics_open(metrics.breakpoint),
            lyrics_follow: true,
            lyrics_last_active: 0,
            seek_dragging: false,
            volume_dragging: false,
            last_volume,
            queue_open: false,
            create_open: false,
            add_to_playlist_for: None,
            toast: startup_toast,
            create_error: None,
            add_playlist_error: None,
            selected_create_tracks: Vec::new(),
            search_filter: SearchFilter::All,
            library_filter: LibraryFilter::All,
            content_scroll: ScrollHandle::new(),
            lyrics_scroll: ScrollHandle::new(),
            sidebar_playlists_scroll: ScrollHandle::new(),
            queue_scroll: ScrollHandle::new(),
            create_scroll: ScrollHandle::new(),
            main_focus: cx.focus_handle(),
            dock_seek_focus: cx.focus_handle().tab_stop(true),
            dock_volume_focus: cx.focus_handle().tab_stop(true),
            focus_registry: FocusRegistry::new(),
            modal_focus_handles: HashMap::new(),
            modal_return_focus: None,
            modal_restore_epoch: 0,
            queue_focus_return_pending: false,
            queue_focus_restore_epoch: 0,
            persistence,
            playback_engine,
            scan_tx,
            scan_rx,
            scanning_local,
            _task: task,
            _subscriptions: vec![
                search_subscription,
                create_filter_subscription,
                create_name_subscription,
                create_desc_subscription,
                add_playlist_subscription,
                bounds_subscription,
                quit_subscription,
            ],
        }
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Return a stable focus handle for a business-identified control.
    ///
    /// Handles are cached across render passes and are never cleared by
    /// theme, locale, or responsive-layout changes. Use [`Self::prune_focus_handles`]
    /// or [`Self::remove_focus_handle`] only when a control can no longer be
    /// rendered.
    pub fn focus_handle(&mut self, key: FocusKey, cx: &mut Context<Self>) -> FocusHandle {
        self.focus_registry
            .get_or_insert_with(key, || cx.focus_handle().tab_stop(true))
    }

    pub fn remove_focus_handle(&mut self, key: &FocusKey) -> Option<FocusHandle> {
        self.focus_registry.remove(key)
    }

    pub fn prune_focus_handles(&mut self, keep: &HashSet<FocusKey>) {
        self.focus_registry.retain(keep);
    }

    pub fn prune_focus_handles_where(&mut self, keep: impl FnMut(&FocusKey) -> bool) {
        self.focus_registry.retain_where(keep);
    }

    pub fn locale(&self) -> Locale {
        self.locale
    }

    pub fn metrics(&self) -> LayoutMetrics {
        layout_for_size(self.width, self.height)
    }

    pub fn is_compact(&self) -> bool {
        self.metrics().breakpoint == Breakpoint::Compact
    }

    pub fn is_medium(&self) -> bool {
        self.metrics().breakpoint == Breakpoint::Medium
    }

    pub fn is_wide(&self) -> bool {
        self.metrics().breakpoint == Breakpoint::Wide
    }

    pub fn region(&self) -> Region {
        Region::from_tag(&self.state.library.settings.region).unwrap_or_else(|| {
            if self.locale == Locale::ZhHansCn {
                Region::ZhCn
            } else {
                Region::EnUs
            }
        })
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.state.current_track()
    }

    pub fn is_playing(&self) -> bool {
        self.state.playback.is_playing
    }

    pub fn progress_fraction(&self) -> f32 {
        let Some(track) = self.state.current_track() else {
            return 0.0;
        };
        self.state.playback.progress_fraction(track.duration_ms)
    }

    pub fn can_go_back(&self) -> bool {
        !self.state.history.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.state.forward_history.is_empty()
    }

    pub fn playlists(&self) -> &[Playlist] {
        &self.state.library.playlists
    }

    pub fn playlist_tracks(&self, id: &PlaylistId) -> Vec<&Track> {
        self.state
            .playlist(id)
            .map(|playlist| {
                playlist
                    .track_ids
                    .iter()
                    .filter_map(|track_id| self.state.library.track(*track_id))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn queue_tracks(&self) -> Vec<&Track> {
        self.state
            .playback
            .queue
            .iter()
            .filter_map(|track_id| self.state.library.track(*track_id))
            .collect()
    }

    pub fn search_results(&self) -> SearchResults {
        self.state.search(&self.query, self.search_filter)
    }

    pub fn active_track_id(&self) -> Option<TrackId> {
        self.state.playback.current_id()
    }

    pub fn is_track_active(&self, id: TrackId) -> bool {
        self.state.playback.current_id() == Some(id)
    }

    pub fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_input.update(cx, |input, cx| {
            input.clear(window, cx);
        });
        if !self.query.is_empty() {
            self.query.clear();
        }
        cx.notify();
    }

    pub fn filtered_library_tracks(&self) -> Vec<&Track> {
        self.state
            .library
            .tracks
            .iter()
            .filter(|track| match self.library_filter {
                LibraryFilter::All => true,
                LibraryFilter::Downloaded => track.local,
                LibraryFilter::HiRes => Self::is_hi_res(track),
            })
            .collect()
    }

    pub fn local_tracks(&self) -> Vec<&Track> {
        self.state
            .library
            .tracks
            .iter()
            .filter(|track| track.local)
            .collect()
    }

    pub fn is_hi_res(track: &Track) -> bool {
        track.sample_rate_khz.unwrap_or(0) >= 48 && track.bit_depth.unwrap_or(0) >= 24
    }

    pub fn create_candidates(&self) -> Vec<&Track> {
        let needle = self.create_filter.trim().to_lowercase();
        self.state
            .library
            .tracks
            .iter()
            .filter(|track| {
                needle.is_empty()
                    || format!(
                        "{} {} {} {}",
                        track.title, track.artist, track.album, track.genre
                    )
                    .to_lowercase()
                    .contains(&needle)
            })
            .collect()
    }

    pub fn selected_create_position(&self, id: TrackId) -> Option<usize> {
        self.selected_create_tracks
            .iter()
            .position(|track_id| *track_id == id)
    }

    pub fn format_time(&self, ms: u32) -> String {
        format_media_duration(ms)
    }

    pub fn format_updated(&self, days: u16) -> String {
        format_relative_days(self.locale, self.region(), days)
    }

    pub fn format_playlist_duration(&self, playlist: &Playlist) -> String {
        format_total_duration(
            self.locale,
            playlist.total_duration_ms(&self.state.library.tracks),
        )
    }

    pub const fn theme_label_key(theme: ThemeId) -> MessageKey {
        match theme {
            ThemeId::AuroraGlass => MessageKey::ThemeAurora,
            ThemeId::NeonPulse => MessageKey::ThemeNeon,
            ThemeId::VinylAtelier => MessageKey::ThemeVinyl,
            ThemeId::EditorialMono => MessageKey::ThemeEditorial,
        }
    }

    pub const fn search_filter_label(filter: SearchFilter) -> MessageKey {
        match filter {
            SearchFilter::All => MessageKey::SearchFilterAll,
            SearchFilter::Playlists => MessageKey::SearchFilterPlaylists,
            SearchFilter::Tracks => MessageKey::SearchFilterTracks,
        }
    }

    pub fn repeat_label_key(&self) -> MessageKey {
        match self.state.playback.repeat {
            RepeatMode::Off => MessageKey::PlayerRepeatOff,
            RepeatMode::All => MessageKey::PlayerRepeatAll,
            RepeatMode::One => MessageKey::PlayerRepeatOne,
        }
    }

    pub fn navigate(&mut self, route: Route, cx: &mut Context<Self>) {
        self.state.navigate(route);
        cx.notify();
    }

    pub fn open_playlist(&mut self, id: PlaylistId, cx: &mut Context<Self>) {
        self.state.open_playlist(id);
        cx.notify();
    }

    pub fn back(&mut self, cx: &mut Context<Self>) {
        self.state.back();
        cx.notify();
    }

    pub fn forward(&mut self, cx: &mut Context<Self>) {
        self.state.forward();
        cx.notify();
    }

    pub fn play_track(&mut self, id: TrackId, cx: &mut Context<Self>) {
        self.state.play_track(id);
        self.apply_playback_to_engine();
        cx.notify();
    }

    pub fn play_playlist(&mut self, id: PlaylistId, start: usize, cx: &mut Context<Self>) {
        self.state.play_playlist(&id, start);
        self.apply_playback_to_engine();
        cx.notify();
    }

    pub fn toggle_playback(&mut self, cx: &mut Context<Self>) {
        self.state.toggle_current_playback();
        self.apply_playback_to_engine();
        cx.notify();
    }

    pub fn next_track(&mut self, cx: &mut Context<Self>) {
        self.state.next_track();
        self.apply_playback_to_engine();
        cx.notify();
    }

    pub fn previous_track(&mut self, cx: &mut Context<Self>) {
        self.state.previous_track();
        self.apply_playback_to_engine();
        cx.notify();
    }

    pub fn seek_fraction(&mut self, fraction: f32, cx: &mut Context<Self>) {
        let Some(duration_ms) = self.state.current_track().map(|track| track.duration_ms) else {
            return;
        };
        self.state.playback.seek_fraction(fraction, duration_ms);
        self.seek_playback_engine(self.state.playback.position_ms);
        cx.notify();
    }

    pub fn set_volume(&mut self, volume: f32, cx: &mut Context<Self>) {
        let volume = volume.clamp(0.0, 1.0);
        self.state.playback.volume = volume;
        if volume > 0.001 {
            self.last_volume = volume;
        }
        if let Some(engine) = &self.playback_engine {
            engine.set_volume(volume);
        }
        cx.notify();
    }

    pub fn choose_local_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: true,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let selected = match receiver.await {
                Ok(Ok(Some(paths))) => paths,
                Ok(Ok(None)) => return,
                Ok(Err(_)) | Err(_) => {
                    let _ = this.update(cx, |app, cx| {
                        app.notify_key(MessageKey::ToastScanPickerFailed, cx);
                    });
                    return;
                }
            };
            if selected.is_empty() {
                return;
            }
            let roots = normalized_roots(selected.into_iter().map(normalized_root).collect());
            let _ = this.update(cx, |app, cx| {
                app.start_local_scan(roots, cx);
            });
        })
        .detach();
    }

    pub fn start_local_scan(&mut self, roots: Vec<String>, cx: &mut Context<Self>) {
        let mut all_roots = self.state.library.local_roots.clone();
        all_roots.extend(roots);
        let roots = normalized_roots(all_roots);
        if roots.is_empty() {
            return;
        }
        if self.scanning_local {
            self.notify_key(MessageKey::ToastScanStarted, cx);
            return;
        }
        if spawn_local_scan(roots, self.scan_tx.clone()) {
            self.scanning_local = true;
            self.notify_key(MessageKey::ToastScanStarted, cx);
        } else {
            self.notify_key(MessageKey::ToastScanFailed, cx);
        }
    }

    pub fn adjust_volume(&mut self, delta: f32, cx: &mut Context<Self>) {
        let volume = (self.state.playback.volume + delta).clamp(0.0, 1.0);
        self.set_volume(volume, cx);
    }

    pub fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        if self.state.playback.volume > 0.0 {
            self.set_volume(0.0, cx);
        } else {
            let restored = if self.last_volume > 0.001 {
                self.last_volume
            } else {
                0.5
            };
            self.set_volume(restored, cx);
        }
    }

    pub fn seek_relative_ms(&mut self, delta_ms: i64, cx: &mut Context<Self>) {
        let position = self.state.playback.position_ms as i64 + delta_ms;
        self.seek_to_ms(position.clamp(0, u32::MAX as i64) as u32, cx);
    }

    /// Whether a text input owns keyboard focus. Global shortcuts must not
    /// steal keys from the IME or from ordinary text editing.
    pub fn keyboard_target_is_text(&self, window: &Window, cx: &Context<Self>) -> bool {
        let search_focused = self.search_input.read(cx).is_focused(window);
        let create_focused = self.create_open
            && (self.create_name_input.read(cx).is_focused(window)
                || self.create_desc_input.read(cx).is_focused(window)
                || self.create_filter_input.read(cx).is_focused(window));
        let add_focused = self.add_to_playlist_for.is_some()
            && self.add_playlist_name_input.read(cx).is_focused(window);
        search_focused || create_focused || add_focused
    }

    /// True only while the focused text input is in an IME composition.
    pub fn ime_is_composing(&self, window: &Window, cx: &Context<Self>) -> bool {
        let mut inputs = vec![&self.search_input];
        if self.create_open {
            inputs.extend([
                &self.create_name_input,
                &self.create_desc_input,
                &self.create_filter_input,
            ]);
        }
        if self.add_to_playlist_for.is_some() {
            inputs.push(&self.add_playlist_name_input);
        }
        inputs
            .into_iter()
            .map(|input| input.read(cx))
            .any(|input| input.is_focused(window) && input.is_composing())
    }

    pub fn modal_open(&self) -> bool {
        self.create_open || self.add_to_playlist_for.is_some()
    }

    /// Shared guard for global shortcuts that must yield to modals, text
    /// editing, and IME composition.
    pub fn global_shortcut_allowed(&self, window: &Window, cx: &Context<Self>) -> bool {
        !self.modal_open()
            && !self.keyboard_target_is_text(window, cx)
            && !self.ime_is_composing(window, cx)
    }

    /// Stable focus handles backed by this app instance, cached by control key
    /// so re-rendering a modal never discards the handle GPUI is focused on.
    pub fn modal_focus_handle(
        &mut self,
        key: ModalFocusKey,
        cx: &mut Context<Self>,
    ) -> FocusHandle {
        if let Some(handle) = self.modal_focus_handles.get(&key) {
            return handle.clone();
        }

        let handle = match &key {
            ModalFocusKey::CreateName => self.create_name_input.read(cx).focus_handle(cx),
            ModalFocusKey::CreateDesc => self.create_desc_input.read(cx).focus_handle(cx),
            ModalFocusKey::CreateFilter => self.create_filter_input.read(cx).focus_handle(cx),
            ModalFocusKey::AddName => self.add_playlist_name_input.read(cx).focus_handle(cx),
            ModalFocusKey::CreateContainer | ModalFocusKey::AddContainer => {
                cx.focus_handle().tab_stop(false)
            }
            _ => cx.focus_handle().tab_stop(true),
        };
        self.modal_focus_handles.insert(key, handle.clone());
        handle
    }

    pub fn modal_focus_keys(&self) -> Vec<ModalFocusKey> {
        let mut keys = Vec::new();
        if self.create_open {
            keys.push(ModalFocusKey::CreateClose);
            keys.push(ModalFocusKey::CreateName);
            keys.push(ModalFocusKey::CreateDesc);
            keys.push(ModalFocusKey::CreateFilter);
            for track_id in &self.selected_create_tracks {
                keys.push(ModalFocusKey::CreateRemove(*track_id));
            }
            for track in self.create_candidates() {
                keys.push(ModalFocusKey::CreateCandidate(track.id));
            }
            keys.push(ModalFocusKey::CreateCancel);
            keys.push(ModalFocusKey::CreateSubmit);
        } else if self.add_to_playlist_for.is_some() {
            keys.push(ModalFocusKey::AddClose);
            keys.push(ModalFocusKey::AddName);
            keys.push(ModalFocusKey::AddSubmit);
            for playlist in self.playlists() {
                keys.push(ModalFocusKey::AddPlaylist(playlist.id.clone()));
            }
        }
        keys
    }

    pub fn focus_modal_step(
        &mut self,
        backwards: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.modal_open() {
            return;
        }
        let container_key = if self.create_open {
            ModalFocusKey::CreateContainer
        } else {
            ModalFocusKey::AddContainer
        };
        let fallback = self.modal_focus_handle(container_key, cx);
        let fallback = if fallback.is_rendered(window) {
            fallback
        } else {
            self.main_focus.clone()
        };
        let keys = self.modal_focus_keys();
        if keys.is_empty() {
            window.focus(&fallback, cx);
            return;
        }

        let handles: Vec<FocusHandle> = keys
            .into_iter()
            .map(|key| self.modal_focus_handle(key, cx))
            .collect();
        let focused = window.focused(cx);
        let current = focused
            .as_ref()
            .and_then(|focused| handles.iter().position(|handle| handle == focused));
        if let Some(index) = next_modal_focus_index(current, handles.len(), backwards) {
            let target = &handles[index];
            if target.is_rendered(window) {
                window.focus(target, cx);
            } else {
                window.focus(&fallback, cx);
            }
        }
    }

    fn remember_modal_return_focus(&mut self, window: &Window, cx: &Context<Self>) {
        if self.modal_open() {
            return;
        }
        self.modal_return_focus = window.focused(cx).map(|handle| handle.downgrade());
        self.modal_restore_epoch = self.modal_restore_epoch.wrapping_add(1);
    }

    /// Restore the control that opened the modal. The next-frame check also
    /// handles success paths that navigate and replace the originating button.
    fn restore_modal_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal_restore_epoch = self.modal_restore_epoch.wrapping_add(1);
        let epoch = self.modal_restore_epoch;
        let saved = self.modal_return_focus.take();
        let immediate = saved
            .as_ref()
            .and_then(|handle| handle.upgrade())
            .filter(|handle| handle.is_rendered(window))
            .unwrap_or_else(|| self.main_focus.clone());
        window.focus(&immediate, cx);
        cx.on_next_frame(window, move |app, window, cx| {
            if app.modal_restore_epoch != epoch || app.modal_open() {
                return;
            }
            let target = saved
                .as_ref()
                .and_then(|handle| handle.upgrade())
                .filter(|handle| handle.is_rendered(window))
                .unwrap_or_else(|| app.main_focus.clone());
            window.focus(&target, cx);
        });
        cx.notify();
    }

    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.navigate(Route::Search, cx);
        self.search_input.update(cx, |input, cx| input.focus(window, cx));
    }

    pub fn close_topmost_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.create_open {
            self.close_create_playlist(window, cx);
        } else if self.add_to_playlist_for.is_some() {
            self.close_add_to_playlist(window, cx);
        } else if self.queue_open {
            self.close_queue(window, cx);
        } else if self.metrics().lyrics_as_drawer && self.lyrics_open {
            self.close_lyrics(window, cx);
        }
    }

    pub fn submit_topmost_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.create_open {
            self.submit_create_playlist(window, cx);
        } else if self.add_to_playlist_for.is_some() {
            self.submit_add_playlist(window, cx);
        }
    }

    pub fn toggle_like(&mut self, id: TrackId, cx: &mut Context<Self>) {
        let was_liked = self.state.library.track(id).map(|track| track.liked);
        self.state.toggle_like(id);
        if let Some(was_liked) = was_liked {
            let key = if was_liked {
                MessageKey::ToastUnliked
            } else {
                MessageKey::ToastLiked
            };
            let text = tr(self.locale, key).to_owned();
            self.notify_toast(text, cx);
        } else {
            cx.notify();
        }
    }

    pub fn toggle_playlist_like(&mut self, id: PlaylistId, cx: &mut Context<Self>) {
        self.state.toggle_playlist_like(&id);
        cx.notify();
    }

    pub fn toggle_shuffle(&mut self, cx: &mut Context<Self>) {
        self.state.playback.shuffle = !self.state.playback.shuffle;
        cx.notify();
    }

    pub fn cycle_repeat(&mut self, cx: &mut Context<Self>) {
        self.state.playback.repeat = self.state.playback.repeat.next();
        cx.notify();
    }

    pub fn set_lyrics_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.lyrics_open = open;
        if open {
            self.queue_open = false;
            self.invalidate_queue_focus_restore();
        }
        cx.notify();
    }

    /// Close the lyrics surface from a pointer or keyboard dismissal. Return
    /// focus to the dock's lyrics toggle on the next frame instead of leaving
    /// it on an unmounted close button or the page behind the compact drawer.
    pub fn close_lyrics(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.lyrics_open {
            return;
        }
        self.set_lyrics_open(false, cx);
        let target = self
            .focus_handle(FocusKey::named("player.lyrics"), cx)
            .downgrade();
        cx.on_next_frame(window, move |app, window, cx| {
            if app.modal_open() || app.lyrics_open {
                return;
            }
            let Some(handle) = target.upgrade() else {
                return;
            };
            if handle.is_rendered(window) {
                window.focus(&handle, cx);
            }
        });
    }

    pub fn toggle_lyrics_translation(&mut self, cx: &mut Context<Self>) {
        self.lyrics_translation = !self.lyrics_translation;
        cx.notify();
    }

    pub fn set_lyrics_follow(&mut self, follow: bool, cx: &mut Context<Self>) {
        self.lyrics_follow = follow;
        if follow {
            if let Some(track) = self.state.current_track() {
                self.lyrics_last_active = track.active_lyric_index(self.state.playback.position_ms);
            }
            self.lyrics_scroll.scroll_to_item(self.lyrics_last_active);
        }
        cx.notify();
    }

    /// Seek to an absolute position in the current track.
    pub fn seek_to_ms(&mut self, position_ms: u32, cx: &mut Context<Self>) {
        let Some(duration_ms) = self.state.current_track().map(|track| track.duration_ms) else {
            return;
        };
        self.seek_fraction(position_ms as f32 / duration_ms as f32, cx);
    }

    pub fn cycle_theme(&mut self, cx: &mut Context<Self>) {
        let next = self.theme.id.next();
        self.set_theme(next, cx);
    }

    pub fn set_theme(&mut self, id: ThemeId, cx: &mut Context<Self>) {
        let changed = self.theme.id != id;
        self.theme = Theme::from_id(id);
        self.state.library.settings.theme = id;
        self.sync_text_inputs(cx);
        if changed {
            let name = tr(self.locale, Self::theme_label_key(id));
            let message = trf(self.locale, MessageKey::ToastThemeChanged, &[("name", name)]);
            self.notify_toast(message, cx);
        } else {
            cx.notify();
        }
    }

    pub fn cycle_locale(&mut self, cx: &mut Context<Self>) {
        let next = self.locale.next();
        self.set_locale(next, cx);
    }

    pub fn set_locale(&mut self, locale: Locale, cx: &mut Context<Self>) {
        let changed = self.locale != locale;
        self.locale = locale;
        self.state.library.settings.interface_locale = Some(locale.tag().to_owned());
        self.state.library.settings.follow_system_locale = false;
        self.sync_text_inputs(cx);
        if changed {
            let message = tr(locale, MessageKey::ToastLanguageChanged).to_owned();
            self.notify_toast(message, cx);
        } else {
            cx.notify();
        }
    }

    pub fn set_region(&mut self, region: Region, cx: &mut Context<Self>) {
        self.state.library.settings.region = region.tag().to_owned();
        cx.notify();
    }

    pub fn cycle_region(&mut self, cx: &mut Context<Self>) {
        let next = self.region().next();
        self.set_region(next, cx);
    }

    /// Open the create-playlist dialog, keeping an unfinished draft intact.
    ///
    /// A draft is only discarded after a successful submission; closing with
    /// Cancel and reopening must not lose the name, description, filter, or
    /// selected tracks.
    pub fn open_create_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.remember_modal_return_focus(window, cx);
        self.invalidate_queue_focus_restore();
        self.create_open = true;
        self.queue_open = false;
        self.add_to_playlist_for = None;
        self.add_playlist_error = None;
        self.create_error = None;
        self.sync_input_error_descriptions(cx);
        self.create_name_input.update(cx, |input, cx| {
            input.focus_and_select_all(window, cx);
        });
        cx.notify();
    }

    pub fn close_create_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.create_open = false;
        self.create_error = None;
        self.sync_input_error_descriptions(cx);
        self.restore_modal_focus(window, cx);
    }

    pub fn toggle_create_track(&mut self, id: TrackId, cx: &mut Context<Self>) {
        if let Some(index) = self.selected_create_tracks.iter().position(|track| *track == id) {
            self.selected_create_tracks.remove(index);
        } else {
            self.selected_create_tracks.push(id);
        }
        cx.notify();
    }

    pub fn submit_create_playlist(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let name = self.create_name_input.read(cx).content().to_string();
        let description = self.create_desc_input.read(cx).content().to_string();
        let trimmed_name = name.trim();
        let trimmed_description = description.trim();

        let validation_error = if trimmed_name.is_empty() {
            Some(MessageKey::CreateNameRequired)
        } else if trimmed_name.chars().count() > 48 {
            Some(MessageKey::CreateNameTooLong)
        } else if trimmed_description.chars().count() > 140 {
            Some(MessageKey::CreateDescriptionTooLong)
        } else {
            None
        };

        if let Some(error) = validation_error {
            self.create_error = Some(error);
            self.sync_input_error_descriptions(cx);
            if error == MessageKey::CreateDescriptionTooLong {
                self.create_desc_input
                    .update(cx, |input, cx| input.focus(window, cx));
            } else {
                self.create_name_input
                    .update(cx, |input, cx| input.focus(window, cx));
            }
            cx.notify();
            return false;
        }

        let playlist_id = self.state.create_playlist(
            trimmed_name,
            trimmed_description,
            self.selected_create_tracks.clone(),
        );
        self.state.open_playlist(playlist_id);

        self.create_name_input.update(cx, |input, cx| {
            input.clear(window, cx);
        });
        self.create_desc_input.update(cx, |input, cx| {
            input.clear(window, cx);
        });
        self.create_filter_input.update(cx, |input, cx| {
            input.clear(window, cx);
        });
        self.create_filter.clear();
        self.selected_create_tracks.clear();
        self.create_error = None;
        self.sync_input_error_descriptions(cx);
        self.create_open = false;
        self.restore_modal_focus(window, cx);

        let toast = trf(
            self.locale,
            MessageKey::ToastPlaylistCreated,
            &[("name", trimmed_name)],
        );
        self.notify_toast(toast, cx);
        true
    }

    pub fn open_add_to_playlist(
        &mut self,
        track_id: TrackId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.library.track(track_id).is_none() {
            return;
        }
        self.remember_modal_return_focus(window, cx);
        self.invalidate_queue_focus_restore();
        self.add_to_playlist_for = Some(track_id);
        self.create_open = false;
        self.queue_open = false;
        self.add_playlist_error = None;
        self.add_playlist_name_input.update(cx, |input, cx| {
            input.clear(window, cx);
            input.focus(window, cx);
        });
        self.sync_input_error_descriptions(cx);
        cx.notify();
    }

    pub fn close_add_to_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.add_to_playlist_for = None;
        self.add_playlist_error = None;
        self.sync_input_error_descriptions(cx);
        self.restore_modal_focus(window, cx);
    }

    pub fn add_track_to_playlist(
        &mut self,
        playlist_id: PlaylistId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(track_id) = self.add_to_playlist_for else {
            return;
        };
        if self.state.library.track(track_id).is_none() {
            return;
        }
        let Some(playlist_name) = self
            .state
            .playlist(&playlist_id)
            .map(|playlist| playlist.name.clone())
        else {
            return;
        };
        let added = self.state.add_track_to_playlist(&playlist_id, track_id);
        self.add_to_playlist_for = None;
        self.add_playlist_error = None;
        self.sync_input_error_descriptions(cx);
        self.restore_modal_focus(window, cx);
        let key = if added {
            MessageKey::ToastAddedToPlaylist
        } else {
            MessageKey::ToastAlreadyInPlaylist
        };
        let message = trf(self.locale, key, &[("name", &playlist_name)]);
        self.notify_toast(message, cx);
    }

    /// Create a playlist from the inline picker input and include the target
    /// track immediately, keeping the current route unchanged.
    pub fn submit_add_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(track_id) = self.add_to_playlist_for else {
            return false;
        };
        if self.state.library.track(track_id).is_none() {
            return false;
        }

        let name = self.add_playlist_name_input.read(cx).content().to_string();
        let trimmed_name = name.trim();
        let validation_error = if trimmed_name.is_empty() {
            Some(MessageKey::CreateNameRequired)
        } else if trimmed_name.chars().count() > 48 {
            Some(MessageKey::CreateNameTooLong)
        } else {
            None
        };

        if let Some(error) = validation_error {
            self.add_playlist_error = Some(error);
            self.sync_input_error_descriptions(cx);
            self.add_playlist_name_input
                .update(cx, |input, cx| input.focus(window, cx));
            cx.notify();
            return false;
        }

        self.state.create_playlist(trimmed_name, "", vec![track_id]);
        self.add_playlist_name_input.update(cx, |input, cx| {
            input.clear(window, cx);
        });
        self.add_to_playlist_for = None;
        self.add_playlist_error = None;
        self.sync_input_error_descriptions(cx);
        self.restore_modal_focus(window, cx);

        let toast = trf(
            self.locale,
            MessageKey::ToastPlaylistCreatedWithTrack,
            &[("name", trimmed_name)],
        );
        self.notify_toast(toast, cx);
        true
    }

    fn invalidate_queue_focus_restore(&mut self) {
        self.queue_focus_return_pending = false;
        self.queue_focus_restore_epoch = self.queue_focus_restore_epoch.wrapping_add(1);
    }

    fn schedule_queue_focus_return(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let epoch = self.queue_focus_restore_epoch;
        let target = self
            .focus_handle(FocusKey::named("player.queue"), cx)
            .downgrade();
        cx.on_next_frame(window, move |app, window, cx| {
            if app.queue_focus_restore_epoch != epoch {
                return;
            }
            let Some(handle) = target.upgrade() else {
                return;
            };
            let lyrics_drawer_open = queue_focus_blocked_by_lyrics(
                app.metrics().lyrics_as_drawer,
                app.lyrics_open,
            );
            if should_restore_queue_focus(
                app.queue_open,
                app.modal_open(),
                lyrics_drawer_open,
                handle.is_rendered(window),
            ) {
                window.focus(&handle, cx);
            }
        });
    }

    pub fn open_queue(&mut self, cx: &mut Context<Self>) {
        self.invalidate_queue_focus_restore();
        self.queue_open = true;
        if self.metrics().lyrics_as_drawer {
            self.lyrics_open = false;
        }
        cx.notify();
    }

    pub fn close_queue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.queue_open {
            return;
        }
        self.queue_open = false;
        self.invalidate_queue_focus_restore();
        self.schedule_queue_focus_return(window, cx);
        cx.notify();
    }

    pub fn toggle_queue(&mut self, cx: &mut Context<Self>) {
        if self.queue_open {
            self.queue_open = false;
            self.queue_focus_return_pending = true;
            self.queue_focus_restore_epoch = self.queue_focus_restore_epoch.wrapping_add(1);
            cx.notify();
        } else {
            self.open_queue(cx);
        }
    }

    pub fn toggle_queue_with_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.queue_open {
            self.close_queue(window, cx);
        } else {
            self.open_queue(cx);
        }
    }

    pub fn set_search_filter(&mut self, filter: SearchFilter, cx: &mut Context<Self>) {
        self.search_filter = filter;
        cx.notify();
    }

    pub fn set_library_filter(&mut self, filter: LibraryFilter, cx: &mut Context<Self>) {
        self.library_filter = filter;
        cx.notify();
    }

    pub fn notify_toast(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.toast = Some(Toast {
            text: text.into(),
            remaining_ms: TOAST_DURATION_MS,
        });
        cx.notify();
    }

    pub fn notify_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.notify_toast(text, cx);
    }

    pub fn notify_key(&mut self, key: MessageKey, cx: &mut Context<Self>) {
        let text = tr(self.locale, key).to_owned();
        self.notify_toast(text, cx);
    }

    pub fn dismiss_toast(&mut self, cx: &mut Context<Self>) {
        self.toast = None;
        cx.notify();
    }

    pub fn sync_text_inputs(&mut self, cx: &mut Context<Self>) {
        let style = input_style(&self.theme);
        let create_style = create_input_style(&self.theme);
        let locale = self.locale;
        let search_placeholder = tr(self.locale, MessageKey::TitleSearchPlaceholder);
        let name_placeholder = tr(self.locale, MessageKey::CreateNamePlaceholder);
        let description_placeholder = tr(self.locale, MessageKey::CreateDescriptionPlaceholder);
        let filter_placeholder = tr(self.locale, MessageKey::CreateSearchTracksPlaceholder);
        let add_playlist_placeholder = tr(self.locale, MessageKey::AddPlaylistCreatePlaceholder);

        self.search_input.update(cx, |input, cx| {
            input.set_style(style.clone(), cx);
            input.set_placeholder(search_placeholder, cx);
            input.set_aria_label(
                tr(locale, MessageKey::TitleSearchPlaceholder),
                cx,
            );
        });
        self.add_playlist_name_input.update(cx, |input, cx| {
            input.set_style(style.clone(), cx);
            input.set_placeholder(add_playlist_placeholder, cx);
            input.set_aria_label(tr(locale, MessageKey::AddPlaylistCreateLabel), cx);
        });
        self.create_name_input.update(cx, |input, cx| {
            input.set_style(create_style.clone(), cx);
            input.set_placeholder(name_placeholder, cx);
            input.set_aria_label(tr(locale, MessageKey::CreateNameLabel), cx);
        });
        self.create_desc_input.update(cx, |input, cx| {
            input.set_style(create_style, cx);
            input.set_placeholder(description_placeholder, cx);
            input.set_aria_label(tr(locale, MessageKey::CreateDescriptionLabel), cx);
        });
        self.create_filter_input.update(cx, |input, cx| {
            input.set_style(style, cx);
            input.set_placeholder(filter_placeholder, cx);
            input.set_aria_label(tr(locale, MessageKey::CreateSelectTracks), cx);
        });
        self.sync_input_error_descriptions(cx);
    }

    /// Keep text-input error descriptions in sync in place, without rebuilding
    /// the input entities or disturbing focus, selection, or IME composition.
    pub fn sync_input_error_descriptions(&mut self, cx: &mut Context<Self>) {
        let locale = self.locale;
        let create_name_error = self
            .create_error
            .filter(|key| {
                matches!(
                    key,
                    MessageKey::CreateNameRequired | MessageKey::CreateNameTooLong
                )
            })
            .map(|key| SharedString::from(tr(locale, key)));
        let create_description_error = self
            .create_error
            .filter(|key| matches!(key, MessageKey::CreateDescriptionTooLong))
            .map(|key| SharedString::from(tr(locale, key)));
        let add_playlist_error = self
            .add_playlist_error
            .map(|key| SharedString::from(tr(locale, key)));

        self.create_name_input.update(cx, |input, cx| {
            input.set_aria_description_option(create_name_error, cx);
        });
        self.create_desc_input.update(cx, |input, cx| {
            input.set_aria_description_option(create_description_error, cx);
        });
        self.add_playlist_name_input.update(cx, |input, cx| {
            input.set_aria_description_option(add_playlist_error, cx);
        });
    }

    pub fn tick(&mut self, delta_ms: u32) {
        self.poll_scan_results();
        self.tick_playback(delta_ms);
        let expired = if let Some(toast) = self.toast.as_mut() {
            let remaining = u32::from(toast.remaining_ms).saturating_sub(delta_ms);
            if remaining == 0 {
                true
            } else {
                toast.remaining_ms = remaining.min(u32::from(u16::MAX)) as u16;
                false
            }
        } else {
            false
        };
        if expired {
            self.toast = None;
        }
        if self.persistence.tick(&self.state, delta_ms) == AutoSaveOutcome::Failed {
            self.toast = Some(Toast {
                text: tr(self.locale, MessageKey::ToastAutosaveFailed).to_owned(),
                remaining_ms: TOAST_DURATION_MS,
            });
        }
    }

    fn apply_playback_to_engine(&self) {
        let Some(engine) = self.playback_engine.as_ref() else {
            return;
        };
        let Some(track_id) = self.state.playback.current_id() else {
            engine.stop();
            return;
        };
        let Some(path) = self.state.library.source_path(track_id) else {
            engine.stop();
            return;
        };
        let playing = self.state.playback.is_playing;
        let position_ms = u64::from(self.state.playback.position_ms);
        let snapshot = engine.snapshot();
        let same_path = snapshot.current_path.as_deref() == Some(Path::new(path));
        if playing {
            if same_path && snapshot.state == PlaybackState::Paused {
                engine.resume();
                if snapshot.position_ms.abs_diff(position_ms) > 200 {
                    engine.seek_ms(position_ms);
                }
            } else if same_path && snapshot.state == PlaybackState::Playing {
                if snapshot.position_ms.abs_diff(position_ms) > 500 {
                    engine.seek_ms(position_ms);
                }
            } else {
                engine.play_path(path);
                if position_ms > 0 {
                    engine.seek_ms(position_ms);
                }
            }
        } else if same_path {
            match snapshot.state {
                PlaybackState::Playing => engine.pause(),
                PlaybackState::Paused => {
                    if snapshot.position_ms.abs_diff(position_ms) > 500 {
                        engine.seek_ms(position_ms);
                    }
                }
                PlaybackState::Stopped => {}
            }
        } else if snapshot.state != PlaybackState::Stopped {
            engine.stop();
        }
    }

    fn seek_playback_engine(&self, position_ms: u32) {
        let Some(engine) = self.playback_engine.as_ref() else {
            return;
        };
        let Some(track_id) = self.state.playback.current_id() else {
            return;
        };
        let Some(path) = self.state.library.source_path(track_id) else {
            return;
        };
        let snapshot = engine.snapshot();
        if snapshot.current_path.as_deref() == Some(Path::new(path)) {
            engine.seek_ms(u64::from(position_ms));
        }
    }

    fn poll_scan_results(&mut self) {
        while let Ok(outcome) = self.scan_rx.try_recv() {
            self.scanning_local = false;
            let issues = outcome.report.issues.len();
            let incoming = outcome
                .report
                .tracks
                .into_iter()
                .map(convert_engine_track)
                .collect::<Vec<_>>();
            let count = incoming.len();
            let before_current = self.state.playback.current_id();
            let was_playing = self.state.playback.is_playing;
            self.state.sync_local_tracks(incoming, outcome.roots);
            if before_current != self.state.playback.current_id() {
                if was_playing && self.state.playback.is_playing {
                    self.apply_playback_to_engine();
                } else if self.state.playback.current_id().is_none() {
                    if let Some(engine) = &self.playback_engine {
                        engine.stop();
                    }
                }
            }
            let text = trf(
                self.locale,
                MessageKey::ToastScanComplete,
                &[
                    ("tracks", &count.to_string()),
                    ("issues", &issues.to_string()),
                ],
            );
            self.toast = Some(Toast {
                text,
                remaining_ms: TOAST_DURATION_MS,
            });
        }
    }

    fn tick_playback(&mut self, delta_ms: u32) {
        let (events, initial_snapshot) = match self.playback_engine.as_ref() {
            Some(engine) => (engine.drain_events(), Some(engine.snapshot())),
            None => {
                self.state.tick(delta_ms);
                return;
            }
        };
        let mut ended_path: Option<PathBuf> = None;
        let mut error_message: Option<String> = None;
        for event in events {
            match event {
                PlayerEvent::TrackEnded { path } => ended_path = Some(path),
                PlayerEvent::Error { message, .. } => error_message = Some(message),
                _ => {}
            }
        }
        if let Some(message) = error_message {
            if self.state.current_source_path().is_some() {
                self.state.playback.is_playing = false;
            }
            let text = trf(
                self.locale,
                MessageKey::ToastPlaybackError,
                &[("message", &message)],
            );
            self.toast = Some(Toast {
                text,
                remaining_ms: TOAST_DURATION_MS,
            });
        }
        if let Some(path) = ended_path {
            let current_path = self.state.current_source_path().map(PathBuf::from);
            if self.state.playback.is_playing && current_path.as_deref() == Some(path.as_path()) {
                self.state.next_track();
                self.apply_playback_to_engine();
            }
        }
        let current_path = self.state.current_source_path().map(PathBuf::from);
        if let Some(path) = current_path {
            let snapshot = self
                .playback_engine
                .as_ref()
                .map(|engine| engine.snapshot())
                .or(initial_snapshot);
            if let Some(snapshot) = snapshot {
                if snapshot.current_path.as_deref() == Some(path.as_path())
                    && matches!(
                        snapshot.state,
                        PlaybackState::Playing | PlaybackState::Paused
                    )
                {
                    let duration = self
                        .state
                        .current_track()
                        .map(|track| track.duration_ms)
                        .unwrap_or(0);
                    self.state.playback.position_ms =
                        snapshot.position_ms.min(u64::from(duration)) as u32;
                }
            }
        } else {
            self.state.tick(delta_ms);
        }
    }
}

fn normalized_root(path: PathBuf) -> String {
    let path = std::path::absolute(&path).unwrap_or(path);
    let mut text = path.to_string_lossy().to_string();
    #[cfg(windows)]
    if let Some(stripped) = text.strip_prefix("\\\\?\\") {
        text = stripped.to_string();
    }
    while text.len() > 3 && (text.ends_with('\\') || text.ends_with('/')) {
        text.pop();
    }
    text
}

fn normalized_roots(roots: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut normalized = Vec::new();
    for root in roots {
        let trimmed = root.trim();
        if trimmed.is_empty() {
            continue;
        }
        let path = normalized_root(PathBuf::from(trimmed));
        if seen.insert(path.to_ascii_lowercase()) {
            normalized.push(path);
        }
    }
    normalized
}

fn spawn_local_scan(roots: Vec<String>, tx: Sender<ScanOutcome>) -> bool {
    std::thread::Builder::new()
        .name("x-music-scan".to_owned())
        .spawn(move || {
            let paths = roots
                .iter()
                .map(PathBuf::from)
                .collect::<Vec<PathBuf>>();
            let report = x_music_engine::library::scan_roots(&paths, &ScanOptions::default());
            let _ = tx.send(ScanOutcome { roots, report });
        })
        .is_ok()
}

fn convert_engine_format(format: MediaFormat) -> AudioFormat {
    match format {
        MediaFormat::Flac => AudioFormat::Flac,
        MediaFormat::Mp3 => AudioFormat::Mp3,
        MediaFormat::Wav => AudioFormat::Wav,
        MediaFormat::Ogg => AudioFormat::Ogg,
        MediaFormat::Aac => AudioFormat::Aac,
        MediaFormat::M4a => AudioFormat::M4a,
        MediaFormat::Aiff => AudioFormat::Aiff,
        MediaFormat::Caf => AudioFormat::Caf,
    }
}

fn convert_engine_lyrics(lyrics: TrackLyrics, duration_ms: u32) -> Vec<LyricLine> {
    if !lyrics.synced.is_empty() {
        return lyrics.synced;
    }
    if let Some(unsynced) = lyrics.unsynced {
        let lines = unsynced
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>();
        if lines.is_empty() {
            return Vec::new();
        }
        let step = (duration_ms / lines.len().max(1) as u32).max(1);
        return lines
            .into_iter()
            .enumerate()
            .map(|(index, line)| LyricLine {
                at_ms: index as u32 * step,
                original: line.to_owned(),
                translation: None,
            })
            .collect();
    }
    Vec::new()
}

fn cover_for_path(path: &str) -> CoverId {
    let mut hash = 2_166_136_261u32;
    for byte in path.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    match hash % 8 {
        0 => CoverId::Polaris,
        1 => CoverId::Night,
        2 => CoverId::Tidal,
        3 => CoverId::Orbit,
        4 => CoverId::Amber,
        5 => CoverId::Rain,
        6 => CoverId::Signal,
        _ => CoverId::Static,
    }
}

fn convert_engine_track(track: EngineLibraryTrack) -> (String, Track) {
    let path = track.path.to_string_lossy().to_string();
    let duration_ms = u32::try_from(track.duration_ms).unwrap_or(u32::MAX);
    let lyrics = convert_engine_lyrics(track.lyrics, duration_ms);
    let title = if track.title.trim().is_empty() {
        track
            .path
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled".to_owned())
    } else {
        track.title
    };
    let track = Track {
        id: TrackId(0),
        title,
        artist: track.artist,
        album: track.album,
        duration_ms,
        format: convert_engine_format(track.format),
        bit_depth: track.bit_depth,
        sample_rate_khz: track.sample_rate_hz.and_then(|hz| {
            if hz == 0 {
                None
            } else {
                Some(((hz as f64) / 1000.0).round().clamp(1.0, u16::MAX as f64) as u16)
            }
        }),
        year: track
            .year
            .and_then(|year| u16::try_from(year).ok())
            .unwrap_or(0),
        genre: track.genre.unwrap_or_default(),
        cover: cover_for_path(&path),
        liked: false,
        local: true,
        added_days_ago: 0,
        lyrics,
    };
    (path, track)
}

fn input_style(theme: &Theme) -> InputStyle {
    InputStyle {
        text: theme.text,
        placeholder: theme.text_tertiary,
        cursor: theme.accent,
        selection: theme.accent_soft,
        background: theme.panel.opacity(0.7),
        border: theme.border,
        focus_border: theme.accent_border,
        font_size: 13.0,
        line_height: 20.0,
        padding_x: 12.0,
        padding_y: 7.0,
        radius: theme.radius_sm,
    }
}

fn create_input_style(theme: &Theme) -> InputStyle {
    InputStyle {
        font_size: 14.0,
        line_height: 22.0,
        padding_x: 13.0,
        padding_y: 10.0,
        radius: theme.radius_md,
        ..input_style(theme)
    }
}

impl Render for XMusicApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme.clone();
        let metrics = self.metrics();
        if std::mem::take(&mut self.queue_focus_return_pending)
            && !self.queue_open
            && !self.modal_open()
            && !queue_focus_blocked_by_lyrics(metrics.lyrics_as_drawer, self.lyrics_open)
        {
            self.schedule_queue_focus_return(window, cx);
        }
        let content_scroll = self.content_scroll.clone();
        let main_focus = self.main_focus.clone();
        let mut root = div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(theme.bg)
            .text_color(theme.text)
            .font(theme.ui_font(400.0))
            .track_focus(&main_focus)
            .key_context("xmusic")
            .on_key_down(cx.listener(|app, event: &KeyDownEvent, window, cx| {
                let stroke = &event.keystroke;
                let plain_tab = stroke.key == "tab"
                    && !stroke.modifiers.control
                    && !stroke.modifiers.alt
                    && !stroke.modifiers.platform
                    && !stroke.modifiers.function;
                if app.modal_open() {
                    if plain_tab && !app.ime_is_composing(window, cx) {
                        window.prevent_default();
                        cx.stop_propagation();
                        app.focus_modal_step(stroke.modifiers.shift, window, cx);
                    }
                    return;
                }
                if plain_tab && !app.ime_is_composing(window, cx) {
                    window.prevent_default();
                    cx.stop_propagation();
                    if stroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    return;
                }
                if stroke.key == "space"
                    && !stroke.modifiers.modified()
                    && !event.is_held
                    && !app.keyboard_target_is_text(window, cx)
                    && !app.ime_is_composing(window, cx)
                {
                    let focused = window.focused(cx);
                    let on_root = focused
                        .as_ref()
                        .is_none_or(|handle| handle == &app.main_focus);
                    if on_root {
                        window.prevent_default();
                        cx.stop_propagation();
                        app.toggle_playback(cx);
                    }
                }
            }))
            .on_action(cx.listener(|app, _: &TogglePlayback, window, cx| {
                if app.global_shortcut_allowed(window, cx) {
                    app.toggle_playback(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &NextTrack, window, cx| {
                if app.global_shortcut_allowed(window, cx) {
                    app.next_track(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &PreviousTrack, window, cx| {
                if app.global_shortcut_allowed(window, cx) {
                    app.previous_track(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &ToggleMute, window, cx| {
                if app.global_shortcut_allowed(window, cx) {
                    app.toggle_mute(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &ToggleLyrics, window, cx| {
                if app.global_shortcut_allowed(window, cx) {
                    let next = !app.lyrics_open;
                    app.set_lyrics_open(next, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &ToggleQueue, window, cx| {
                if app.global_shortcut_allowed(window, cx) {
                    app.toggle_queue_with_window(window, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &OpenSearch, window, cx| {
                if !app.modal_open() && !app.ime_is_composing(window, cx) {
                    app.focus_search(window, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &CreatePlaylist, window, cx| {
                if app.global_shortcut_allowed(window, cx) {
                    app.open_create_playlist(window, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &OpenSettings, window, cx| {
                if app.global_shortcut_allowed(window, cx) {
                    app.navigate(Route::Settings, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &GoBack, window, cx| {
                if app.global_shortcut_allowed(window, cx) {
                    app.back(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &GoForward, window, cx| {
                if app.global_shortcut_allowed(window, cx) {
                    app.forward(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &SeekForward, window, cx| {
                if app.global_shortcut_allowed(window, cx) {
                    app.seek_relative_ms(5_000, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &SeekBackward, window, cx| {
                if app.global_shortcut_allowed(window, cx) {
                    app.seek_relative_ms(-5_000, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &CloseModal, window, cx| {
                if !app.ime_is_composing(window, cx) {
                    app.close_topmost_overlay(window, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &SubmitModal, window, cx| {
                if !app.ime_is_composing(window, cx) {
                    app.submit_topmost_overlay(window, cx);
                }
            }))
            .child(components::titlebar::render(self, window, cx));

        let mut middle = div()
            .relative()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_row()
            .overflow_hidden()
            .child(components::sidebar::render(self, window, cx));

        let content = div()
            .id("xmusic-content-scroll")
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&content_scroll)
            .child(components::pages::render(self, window, cx));

        let mut main_area = div()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .flex()
            .flex_row()
            .overflow_hidden();

        main_area = main_area.child(content);
        if !metrics.lyrics_as_drawer && self.lyrics_open {
            main_area = main_area.child(components::lyrics_panel::render(self, window, cx));
        }
        middle = middle.child(main_area);
        root = root
            .child(middle)
            .child(components::player_dock::render(self, window, cx));

        if metrics.lyrics_as_drawer && self.lyrics_open {
            root = root.child(components::lyrics_panel::render(self, window, cx));
        }

        if self.create_open {
            root = root.child(components::create_playlist::render(self, window, cx));
        }

        root.child(components::overlays::render(self, window, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ListFocusMove, list_focus_move_for_key, list_focus_target, next_modal_focus_index,
        queue_focus_blocked_by_lyrics, should_restore_queue_focus,
    };
    use gpui::Modifiers;
    use x_music_core::TrackId;

    #[test]
    fn modal_focus_cycle_empty_list_has_no_target() {
        assert_eq!(next_modal_focus_index(None, 0, false), None);
        assert_eq!(next_modal_focus_index(Some(0), 0, true), None);
    }

    #[test]
    fn modal_focus_cycle_enters_from_first_or_last() {
        assert_eq!(next_modal_focus_index(None, 4, false), Some(0));
        assert_eq!(next_modal_focus_index(None, 4, true), Some(3));
        assert_eq!(next_modal_focus_index(Some(9), 4, false), Some(0));
        assert_eq!(next_modal_focus_index(Some(9), 4, true), Some(3));
    }

    #[test]
    fn modal_focus_cycle_wraps_at_both_ends() {
        assert_eq!(next_modal_focus_index(Some(0), 4, false), Some(1));
        assert_eq!(next_modal_focus_index(Some(3), 4, false), Some(0));
        assert_eq!(next_modal_focus_index(Some(0), 4, true), Some(3));
        assert_eq!(next_modal_focus_index(Some(3), 4, true), Some(2));
    }

    #[test]
    fn modal_focus_cycle_handles_single_control_and_middle_steps() {
        assert_eq!(next_modal_focus_index(Some(0), 1, false), Some(0));
        assert_eq!(next_modal_focus_index(Some(0), 1, true), Some(0));
        assert_eq!(next_modal_focus_index(Some(2), 5, false), Some(3));
        assert_eq!(next_modal_focus_index(Some(2), 5, true), Some(1));
    }

    #[test]
    fn list_focus_move_maps_navigation_keys_and_rejects_modifiers() {
        let plain = Modifiers::default();
        assert_eq!(list_focus_move_for_key("up", &plain), Some(ListFocusMove::Previous));
        assert_eq!(list_focus_move_for_key("down", &plain), Some(ListFocusMove::Next));
        assert_eq!(list_focus_move_for_key("home", &plain), Some(ListFocusMove::First));
        assert_eq!(list_focus_move_for_key("end", &plain), Some(ListFocusMove::Last));
        assert_eq!(list_focus_move_for_key("enter", &plain), None);
        assert_eq!(list_focus_move_for_key("space", &plain), None);
        assert_eq!(list_focus_move_for_key("tab", &plain), None);

        let modified = [
            Modifiers {
                control: true,
                ..Modifiers::default()
            },
            Modifiers {
                alt: true,
                ..Modifiers::default()
            },
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
            Modifiers {
                platform: true,
                ..Modifiers::default()
            },
            Modifiers {
                function: true,
                ..Modifiers::default()
            },
        ];
        for modifiers in modified {
            assert_eq!(list_focus_move_for_key("down", &modifiers), None);
            assert_eq!(list_focus_move_for_key("home", &modifiers), None);
        }
    }

    #[test]
    fn list_focus_target_handles_empty_and_single_item_lists() {
        for movement in [
            ListFocusMove::Previous,
            ListFocusMove::Next,
            ListFocusMove::First,
            ListFocusMove::Last,
        ] {
            assert_eq!(list_focus_target(None, 0, movement), None);
            assert_eq!(list_focus_target(Some(0), 0, movement), None);
            assert_eq!(list_focus_target(Some(3), 0, movement), None);
            assert_eq!(list_focus_target(None, 1, movement), Some(0));
            assert_eq!(list_focus_target(Some(0), 1, movement), Some(0));
            assert_eq!(list_focus_target(Some(4), 1, movement), Some(0));
        }
    }

    #[test]
    fn list_focus_target_wraps_and_clamps_out_of_range_positions() {
        assert_eq!(list_focus_target(Some(0), 4, ListFocusMove::Next), Some(1));
        assert_eq!(list_focus_target(Some(3), 4, ListFocusMove::Next), Some(0));
        assert_eq!(list_focus_target(Some(0), 4, ListFocusMove::Previous), Some(3));
        assert_eq!(list_focus_target(Some(3), 4, ListFocusMove::Previous), Some(2));
        assert_eq!(list_focus_target(Some(2), 4, ListFocusMove::First), Some(0));
        assert_eq!(list_focus_target(Some(0), 4, ListFocusMove::Last), Some(3));

        assert_eq!(list_focus_target(None, 4, ListFocusMove::Next), Some(0));
        assert_eq!(list_focus_target(None, 4, ListFocusMove::Previous), Some(3));
        assert_eq!(list_focus_target(Some(9), 4, ListFocusMove::Next), Some(0));
        assert_eq!(list_focus_target(Some(9), 4, ListFocusMove::Previous), Some(3));
        assert_eq!(list_focus_target(Some(9), 4, ListFocusMove::First), Some(0));
        assert_eq!(list_focus_target(Some(9), 4, ListFocusMove::Last), Some(3));
    }

    #[test]
    fn list_focus_target_steps_through_duplicate_track_positions() {
        let queue = [TrackId(7), TrackId(7), TrackId(7)];
        assert_eq!(queue[0], queue[1]);
        let mut position = Some(0);
        let mut visited = Vec::new();
        for _ in 0..queue.len() {
            position = list_focus_target(position, queue.len(), ListFocusMove::Next);
            visited.push(position.expect("duplicate rows stay reachable by position"));
        }
        assert_eq!(visited, vec![1, 2, 0]);
        assert_eq!(list_focus_target(Some(0), queue.len(), ListFocusMove::Previous), Some(2));
    }

    #[test]
    fn queue_focus_restore_requires_closed_surfaces_and_rendered_target() {
        assert!(should_restore_queue_focus(false, false, false, true));
        assert!(!should_restore_queue_focus(true, false, false, true));
        assert!(!should_restore_queue_focus(false, true, false, true));
        assert!(!should_restore_queue_focus(false, false, true, true));
        assert!(!should_restore_queue_focus(false, false, false, false));
        assert!(!should_restore_queue_focus(true, true, true, false));
    }

    #[test]
    fn queue_focus_restore_ignores_inline_lyrics_and_blocks_compact_drawer() {
        assert!(!queue_focus_blocked_by_lyrics(false, false));
        assert!(!queue_focus_blocked_by_lyrics(false, true));
        assert!(!queue_focus_blocked_by_lyrics(true, false));
        assert!(queue_focus_blocked_by_lyrics(true, true));
        assert!(should_restore_queue_focus(
            false,
            false,
            queue_focus_blocked_by_lyrics(false, true),
            true
        ));
        assert!(!should_restore_queue_focus(
            false,
            false,
            queue_focus_blocked_by_lyrics(true, true),
            true
        ));
    }
}
