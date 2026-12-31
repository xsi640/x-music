use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    time::{Duration, Instant},
};

use gpui::{
    AppContext as _, Context, Entity, FocusHandle, Focusable as _, KeyDownEvent, Modifiers,
    MouseButton, MouseMoveEvent, PathPromptOptions, Render, ScrollHandle, SharedString,
    Subscription, Task, WeakFocusHandle, Window, actions, div, point, prelude::*, px,
};
use x_music_core::{
    AppState, AudioFormat, CoverId, LocalSource, LyricLine, OnlineSource, Playlist,
    PlaylistId, PlaylistKind, RepeatMode, Route, SearchFilter, ThemeId, Track, TrackId,
};
use x_music_engine::{
    CancellationToken, CommunityProvider, CoverArt, LibraryTrack as EngineLibraryTrack,
    LyricsSource, MediaFormat, PlaybackEngine, PlaybackState, PlayerEvent, ProviderError,
    ProviderErrorCode, ProviderLyrics, ProviderRegistry, ProviderResult, ProviderSearchPage,
    ProviderSearchRequest, ProviderTrack, ProviderTrackInfo, ScanOptions, ScanProgress,
    ScanReport, StreamWait, TrackLyrics, can_probe_audio, download_url_to_file_streaming,
    lyrics::{merge_translations, parse_lyrics_text},
};
use x_music_i18n::{
    Locale, MessageKey, Region, format_media_duration, format_number, format_relative_days,
    format_storage_size, format_total_duration, tr, trf,
};

use crate::{
    a11y::{FocusKey, FocusRegistry},
    components,
    operations::{OperationKind, OperationTracker},
    responsive::{Breakpoint, LayoutMetrics, default_lyrics_open, layout_for_size},
    storage::{self, AutoSaveOutcome, LoadStatus, PersistenceManager},
    system::{SystemCommand, SystemIntegration, TrayState},
    text_input::{InputStyle, TextInput},
    theme::Theme,
    updater::{self, StagedUpdate, UpdateCheckOutcome},
};

pub const TOAST_DURATION_MS: u16 = 4_000;
const TICK_INTERVAL_MS: u64 = 250;
const ONLINE_SEARCH_DEBOUNCE_MS: u16 = 350;
const ONLINE_SEARCH_LIMIT: usize = 60;
const STREAM_START_BYTES: u64 = 128 * 1024;
const MAX_BACKGROUND_ONLINE_DOWNLOADS: usize = 2;

fn sync_recent_view_snapshot(
    route: Route,
    recent_ids: &[TrackId],
    snapshot: &mut Option<Vec<TrackId>>,
) {
    if route == Route::Recent {
        *snapshot = Some(recent_ids.to_vec());
    } else {
        *snapshot = None;
    }
}

fn route_page_animation_id(route: Route) -> &'static str {
    match route {
        Route::Discover => "page-discover",
        Route::Search => "page-search",
        Route::Library => "page-library",
        Route::Playlists => "page-playlists",
        Route::Playlist => "page-playlist",
        Route::Recent => "page-recent",
        Route::Favorites => "page-favorites",
        Route::Local => "page-local",
        Route::Settings => "page-settings",
    }
}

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
        OpenAboutApp,
        QuitApp,
        HideApp,
        MinimizeWindow,
        ZoomWindow,
        ToggleFullscreen,
        CloseWindow,
    ]
);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchSource {
    Local,
    #[default]
    Online,
}

impl SearchSource {
    pub const ALL: [Self; 2] = [Self::Online, Self::Local];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsSection {
    #[default]
    Appearance,
    Language,
    Playback,
    Online,
    Cache,
    About,
}

impl SettingsSection {
    pub const ALL: [Self; 6] = [
        Self::Appearance,
        Self::Language,
        Self::Playback,
        Self::Online,
        Self::Cache,
        Self::About,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LibraryBrowse {
    #[default]
    Songs,
    Artists,
    Albums,
}

impl LibraryBrowse {
    pub const ALL: [Self; 3] = [Self::Songs, Self::Artists, Self::Albums];

    pub const fn message_key(self) -> MessageKey {
        match self {
            Self::Songs => MessageKey::LibraryBrowseSongs,
            Self::Artists => MessageKey::LibraryBrowseArtists,
            Self::Albums => MessageKey::LibraryBrowseAlbums,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastKind {
    #[default]
    Info,
    Success,
    Error,
}

#[derive(Clone)]
struct ScrollbarDragState {
    handle: ScrollHandle,
    track_top: f32,
    track_height: f32,
    thumb_height: f32,
    grab_offset: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    pub text: String,
    pub remaining_ms: u16,
    pub kind: ToastKind,
}

/// Open right-click context menu for a track row.
#[derive(Clone, Debug)]
pub struct TrackContextMenu {
    pub track_id: TrackId,
    pub playlist_id: Option<PlaylistId>,
    pub position: gpui::Point<gpui::Pixels>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfirmAction {
    DeleteLocalTracks(Vec<TrackId>),
    DeletePlaylist(PlaylistId),
    ClearOnlineCache,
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
    ConfirmContainer,
    ConfirmCancel,
    ConfirmAccept,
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

fn should_restore_queue_focus(
    queue_open: bool,
    modal_open: bool,
    target_rendered: bool,
) -> bool {
    !queue_open && !modal_open && target_rendered
}

struct ScanOutcome {
    roots: Vec<String>,
    report: ScanReport,
    notify_completion: bool,
}

#[derive(Clone, Debug)]
pub struct OnlineSearchItem {
    pub provider_id: String,
    pub track: ProviderTrack,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnlineSearchStatus {
    Idle,
    Loading,
    Loaded,
    Failed(String),
}

#[derive(Clone, Debug)]
struct OnlineTrackMeta {
    provider_id: String,
    remote_id: String,
    info: ProviderTrackInfo,
}

struct OnlineSearchOutcome {
    seq: u64,
    query: String,
    provider_id: String,
    offset: usize,
    result: ProviderResult<ProviderSearchPage>,
}

enum OnlineJobOutcome {
    AudioStreaming {
        track_id: TrackId,
        path: PathBuf,
        stream: StreamWait,
    },
    AudioReady {
        track_id: TrackId,
        meta: OnlineTrackMeta,
        result: ProviderResult<PathBuf>,
        notify_error: bool,
    },
    LyricsReady {
        track_id: TrackId,
        result: ProviderResult<ProviderLyrics>,
    },
    CoverReady {
        track_id: TrackId,
        result: ProviderResult<PathBuf>,
    },
    RecoveredOnlineTrack {
        track_id: TrackId,
        provider_id: String,
        result: ProviderResult<ProviderTrack>,
    },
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
    pub lyrics_last_track: Option<TrackId>,
    pub lyrics_last_viewport_height: f32,
    pub seek_dragging: bool,
    pub volume_dragging: bool,
    pub last_volume: f32,
    pub queue_open: bool,
    pub create_open: bool,
    pub add_to_playlist_for: Option<TrackId>,
    pub add_to_playlist_targets: Vec<TrackId>,
    pub selected_track_ids: Vec<TrackId>,
    pub selection_anchor: Option<TrackId>,
    pub context_menu: Option<TrackContextMenu>,
    pub toast: Option<Toast>,
    pub(crate) operations: OperationTracker,
    recent_view_ids: Option<Vec<TrackId>>,
    pub create_error: Option<MessageKey>,
    pub add_playlist_error: Option<MessageKey>,
    pub selected_create_tracks: Vec<TrackId>,
    pub search_source: SearchSource,
    pub settings_section: SettingsSection,
    pub library_browse: LibraryBrowse,
    pub library_artist_key: Option<String>,
    pub library_album_key: Option<String>,
    pub content_scroll: ScrollHandle,
    pub lyrics_scroll: ScrollHandle,
    pub sidebar_playlists_scroll: ScrollHandle,
    pub queue_scroll: ScrollHandle,
    pub create_scroll: ScrollHandle,
    pub create_details_scroll: ScrollHandle,
    pub create_selected_scroll: ScrollHandle,
    pub create_body_scroll: ScrollHandle,
    pub add_to_playlist_scroll: ScrollHandle,
    scrollbar_drag: Option<ScrollbarDragState>,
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
    providers: ProviderRegistry,
    online_results: Vec<OnlineSearchItem>,
    pub online_status: OnlineSearchStatus,
    online_next_offset: Option<usize>,
    online_loading_more: bool,
    online_search_seq: u64,
    online_search_pending_ms: Option<u16>,
    online_search_cancel: Option<CancellationToken>,
    online_search_tx: Sender<OnlineSearchOutcome>,
    online_search_rx: Receiver<OnlineSearchOutcome>,
    online_job_tx: Sender<OnlineJobOutcome>,
    online_job_rx: Receiver<OnlineJobOutcome>,
    pub pending_update: Option<StagedUpdate>,
    update_rx: Receiver<UpdateCheckOutcome>,
    online_tracks: HashMap<TrackId, OnlineTrackMeta>,
    recovering_online_tracks: HashSet<TrackId>,
    search_materialized_online_ids: HashSet<TrackId>,
    online_audio_paths: HashMap<TrackId, PathBuf>,
    online_streams: HashMap<TrackId, StreamWait>,
    online_pending_audio: HashSet<TrackId>,
    online_background_queue: VecDeque<TrackId>,
    online_background_active: HashSet<TrackId>,
    auto_skipped_tracks: HashSet<TrackId>,
    pub confirm_action: Option<ConfirmAction>,
    online_lyrics_loaded: HashSet<TrackId>,
    local_lyrics_loaded: HashSet<TrackId>,
    online_cover_loaded: HashSet<TrackId>,
    online_track_lookup: HashMap<(String, String), TrackId>,
    online_covers: HashMap<TrackId, PathBuf>,
    system: SystemIntegration,
    scan_tx: Sender<ScanOutcome>,
    scan_rx: Receiver<ScanOutcome>,
    scan_progress_tx: Sender<ScanProgress>,
    scan_progress_rx: Receiver<ScanProgress>,
    scan_cancel: Option<Arc<AtomicBool>>,
    pub scanning_local: bool,
    pub scan_cancelling: bool,
    pub scan_progress: Option<ScanProgress>,
    pub missing_tracks: HashSet<TrackId>,
    pub audio_error: Option<String>,
    pub online_cache_bytes: u64,
    local_covers: HashMap<TrackId, PathBuf>,
    pub _task: Task<()>,
    pub _subscriptions: Vec<Subscription>,
}

impl XMusicApp {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        mut loaded: storage::LoadResult,
    ) -> Self {
        let load_status = loaded.status;
        if matches!(
            load_status,
            LoadStatus::FirstRun
                | LoadStatus::RestoredDefaults
                | LoadStatus::ReadFailed
                | LoadStatus::UnsupportedVersion
        ) {
            // Fallback states start as a clean, paused empty library so launch
            // never dirties a protected state file before user interaction.
            loaded.state.playback.is_playing = false;
            loaded.state.playback.position_ms = 0;
        }
        let persistence = PersistenceManager::from_load(&loaded);
        if loaded.state.route == Route::Search {
            loaded.state.exit_search();
        }
        let state = loaded.state;
        let initial_reduce_motion = state.library.settings.reduce_motion;
        let initial_crossfade_ms = state.library.settings.crossfade_ms;
        cx.set_reduce_motion(initial_reduce_motion);
        let missing_tracks: HashSet<TrackId> = state
            .library
            .local_sources
            .iter()
            .filter(|source| !Path::new(&source.path).exists())
            .map(|source| source.track_id)
            .collect();
        let online_cache_bytes = storage::online_cache_size(&storage::online_cache_dir(
            state.library.settings.online_cache_dir.as_deref(),
        ));
        let (playback_engine, audio_error) = match PlaybackEngine::new() {
            Ok(engine) => {
                engine.set_volume(state.playback.volume.clamp(0.0, 1.0));
                engine.set_crossfade_ms(u32::from(initial_crossfade_ms));
                (Some(engine), None)
            }
            Err(error) => (None, Some(error.to_string())),
        };
        let (scan_tx, scan_rx) = mpsc::channel();
        let (scan_progress_tx, scan_progress_rx) = mpsc::channel();
        let (online_search_tx, online_search_rx) = mpsc::channel();
        let (online_job_tx, online_job_rx) = mpsc::channel();
        let (update_tx, update_rx) = mpsc::channel();
        if updater::update_checks_enabled() {
            let _ = std::thread::Builder::new()
                .name("x-music-update".to_owned())
                .spawn(move || {
                    updater::cleanup_after_restart();
                    std::thread::sleep(Duration::from_millis(
                        updater::UPDATE_STARTUP_DELAY_MS,
                    ));
                    updater::run_update_check(env!("CARGO_PKG_VERSION"), update_tx);
                });
        }
        let mut providers = ProviderRegistry::new();
        providers.register(Arc::new(CommunityProvider::new()));
        let startup_roots = normalized_roots(state.library.local_roots.clone());
        let system = SystemIntegration::start();
        attach_system_window(&system, window);
        let (scanning_local, scan_cancel) = if startup_roots.is_empty() {
            (false, None)
        } else {
            let cancel = Arc::new(AtomicBool::new(false));
            if spawn_local_scan(
                startup_roots,
                scan_tx.clone(),
                scan_progress_tx.clone(),
                cancel.clone(),
                false,
            ) {
                (true, Some(cancel))
            } else {
                (false, None)
            }
        };
        let scan_progress = scanning_local.then(ScanProgress::default);
        let mut operations = OperationTracker::default();
        if scanning_local {
            operations.begin(OperationKind::Scan);
            operations.set_processed(OperationKind::Scan, Some(0));
        }
        let recent_view_ids =
            (state.route == Route::Recent).then(|| state.library.recent_ids.clone());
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
                if this.query.trim().is_empty() {
                    if this.state.route == Route::Search {
                        this.exit_search_state(cx);
                    }
                } else if this.state.route != Route::Search {
                    this.enter_search(cx);
                }
                this.schedule_online_search();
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
            app.system.shutdown();
            let persistence_state = app.state_for_persistence();
            app.persistence.flush(&persistence_state);
            std::future::ready(())
        });

        let startup_toast = match load_status {
            LoadStatus::RestoredDefaults => Some(Toast {
                text: tr(locale, MessageKey::ToastStateReset).to_owned(),
                remaining_ms: TOAST_DURATION_MS,
                kind: ToastKind::Info,
            }),
            LoadStatus::ReadFailed => Some(Toast {
                text: tr(locale, MessageKey::ToastStateUnreadable).to_owned(),
                remaining_ms: TOAST_DURATION_MS,
                kind: ToastKind::Error,
            }),
            LoadStatus::UnsupportedVersion => Some(Toast {
                text: tr(locale, MessageKey::ToastStateUnsupported).to_owned(),
                remaining_ms: TOAST_DURATION_MS,
                kind: ToastKind::Error,
            }),
            LoadStatus::Loaded | LoadStatus::FirstRun => None,
        };

        let task = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(TICK_INTERVAL_MS))
                    .await;
                let updated = this.update(cx, |app, cx| {
                    if app.tick(TICK_INTERVAL_MS as u32, cx) {
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    return;
                }
            }
        });

        let mut online_tracks: HashMap<TrackId, OnlineTrackMeta> = HashMap::new();
        let mut online_track_lookup = state
            .library
            .local_sources
            .iter()
            .filter(|source| {
                source.cached && !source.provider_id.is_empty() && !source.remote_id.is_empty()
            })
            .map(|source| {
                (
                    (source.provider_id.clone(), source.remote_id.clone()),
                    source.track_id,
                )
            })
            .collect::<HashMap<_, _>>();
        for source in &state.library.online_sources {
            let Some(track) = state.library.track(source.track_id) else {
                continue;
            };
            let meta = OnlineTrackMeta {
                provider_id: source.provider_id.clone(),
                remote_id: source.remote_id.clone(),
                info: ProviderTrackInfo {
                    title: track.title.clone(),
                    artist: track.artist.clone(),
                    album: track.album.clone(),
                    duration_ms: u64::from(track.duration_ms),
                    cover_url: None,
                },
            };
            online_track_lookup
                .entry((meta.provider_id.clone(), meta.remote_id.clone()))
                .or_insert(source.track_id);
            online_tracks.insert(source.track_id, meta);
        }

        let mut app = Self {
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
            lyrics_last_track: None,
            lyrics_last_viewport_height: 0.0,
            seek_dragging: false,
            volume_dragging: false,
            last_volume,
            queue_open: false,
            create_open: false,
            add_to_playlist_for: None,
            add_to_playlist_targets: Vec::new(),
            selected_track_ids: Vec::new(),
            selection_anchor: None,
            context_menu: None,
            toast: startup_toast,
            operations,
            recent_view_ids,
            create_error: None,
            add_playlist_error: None,
            selected_create_tracks: Vec::new(),
            search_source: SearchSource::Online,
            settings_section: SettingsSection::Appearance,
            library_browse: LibraryBrowse::Songs,
            library_artist_key: None,
            library_album_key: None,
            content_scroll: ScrollHandle::new(),
            lyrics_scroll: ScrollHandle::new(),
            sidebar_playlists_scroll: ScrollHandle::new(),
            queue_scroll: ScrollHandle::new(),
            create_scroll: ScrollHandle::new(),
            create_details_scroll: ScrollHandle::new(),
            create_selected_scroll: ScrollHandle::new(),
            create_body_scroll: ScrollHandle::new(),
            add_to_playlist_scroll: ScrollHandle::new(),
            scrollbar_drag: None,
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
            providers,
            online_results: Vec::new(),
            online_status: OnlineSearchStatus::Idle,
            online_next_offset: None,
            online_loading_more: false,
            online_search_seq: 0,
            online_search_pending_ms: None,
            online_search_cancel: None,
            online_search_tx,
            online_search_rx,
            online_job_tx,
            online_job_rx,
            pending_update: None,
            update_rx,
            online_tracks,
            recovering_online_tracks: HashSet::new(),
            search_materialized_online_ids: HashSet::new(),
            online_audio_paths: HashMap::new(),
            online_streams: HashMap::new(),
            online_pending_audio: HashSet::new(),
            online_background_queue: VecDeque::new(),
            online_background_active: HashSet::new(),
            auto_skipped_tracks: HashSet::new(),
            confirm_action: None,
            online_lyrics_loaded: HashSet::new(),
            local_lyrics_loaded: HashSet::new(),
            online_cover_loaded: HashSet::new(),
            online_track_lookup,
            online_covers: HashMap::new(),
            system,
            scan_tx,
            scan_rx,
            scan_progress_tx,
            scan_progress_rx,
            scan_cancel,
            scanning_local,
            scan_cancelling: false,
            scan_progress,
            missing_tracks,
            audio_error,
            online_cache_bytes,
            local_covers: HashMap::new(),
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
        };
        if let Some(id) = app.state.playback.current_id() {
            app.ensure_local_lyrics(id, cx);
        }
        app.queue_saved_online_downloads(cx);
        app.recover_orphan_online_tracks();
        app.sync_system_tray();
        app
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
        Region::EnUs
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.state.current_track()
    }

    pub fn track_cover_path(&self, track_id: TrackId) -> Option<&Path> {
        self.online_covers
            .get(&track_id)
            .or_else(|| self.local_covers.get(&track_id))
            .map(PathBuf::as_path)
            .or_else(|| {
                self.state
                    .library
                    .source_cover_path(track_id)
                    .map(Path::new)
            })
    }

    pub fn online_results(&self) -> &[OnlineSearchItem] {
        &self.online_results
    }

    pub fn online_status(&self) -> &OnlineSearchStatus {
        &self.online_status
    }

    pub fn online_loading_more(&self) -> bool {
        self.online_loading_more
    }

    pub fn online_search_tracks(&self) -> Vec<Track> {
        self.online_results
            .iter()
            .filter_map(|item| {
                let track_id = self.online_track_lookup.get(&(
                    item.provider_id.clone(),
                    item.track.id.clone(),
                ))?;
                self.state
                    .library
                    .track(*track_id)
                    .map(track_for_display)
            })
            .collect()
    }

    pub fn has_enabled_online_provider(&self) -> bool {
        self.providers.providers().iter().any(|provider| {
            provider.capabilities().search_tracks && self.provider_enabled(provider.id())
        })
    }

    fn state_for_persistence(&self) -> AppState {
        let mut base = self.state.clone();
        if base.route == Route::Search {
            base.exit_search();
        }
        if self.online_tracks.is_empty() && base.library.online_sources.is_empty() {
            return base;
        }
        let mut state = base;
        let online_ids: HashSet<TrackId> = self
            .online_tracks
            .keys()
            .copied()
            .chain(
                self.state
                    .library
                    .online_sources
                    .iter()
                    .map(|source| source.track_id),
            )
            .collect();
        let mut keep_online: HashSet<TrackId> = state
            .library
            .playlists
            .iter()
            .flat_map(|playlist| playlist.track_ids.iter().copied())
            .filter(|id| online_ids.contains(id))
            .collect();
        for id in &self.add_to_playlist_targets {
            if online_ids.contains(id) {
                keep_online.insert(*id);
            }
        }
        if let Some(id) = self.add_to_playlist_for
            && online_ids.contains(&id)
        {
            keep_online.insert(id);
        }
        state
            .library
            .tracks
            .retain(|track| {
                !online_ids.contains(&track.id)
                    || keep_online.contains(&track.id)
                    || track.liked
            });
        let kept_online_ids: HashSet<TrackId> = state
            .library
            .tracks
            .iter()
            .filter(|track| {
                online_ids.contains(&track.id)
                    && (keep_online.contains(&track.id) || track.liked)
            })
            .map(|track| track.id)
            .collect();
        state
            .library
            .online_sources
            .retain(|source| kept_online_ids.contains(&source.track_id));
        state
    }

    pub fn is_online_track(&self, track_id: TrackId) -> bool {
        self.online_tracks.contains_key(&track_id)
    }

    pub fn is_online_audio_loading(&self, track_id: TrackId) -> bool {
        self.is_online_track(track_id) && self.online_pending_audio.contains(&track_id)
    }

    pub fn online_result_loading(&self, index: usize) -> bool {
        self.online_result_track_id(index)
            .is_some_and(|track_id| self.online_pending_audio.contains(&track_id))
    }

    pub fn online_result_active(&self, index: usize) -> bool {
        self.online_result_track_id(index)
            .is_some_and(|track_id| self.state.playback.current_id() == Some(track_id))
    }

    fn online_result_track_id(&self, index: usize) -> Option<TrackId> {
        let item = self.online_results.get(index)?;
        self.online_track_lookup
            .get(&(item.provider_id.clone(), item.track.id.clone()))
            .copied()
            .or_else(|| {
                self.state
                    .library
                    .cached_online_source(&item.provider_id, &item.track.id)
                    .map(|source| source.track_id)
            })
    }

    pub fn playlist_cover_paths(&self, playlist: &Playlist) -> Vec<Option<PathBuf>> {
        playlist
            .track_ids
            .iter()
            .filter_map(|track_id| self.track_cover_path(*track_id).map(PathBuf::from))
            .take(4)
            .map(Some)
            .collect()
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

    pub fn visible_playlists(&self) -> Vec<&Playlist> {
        self.state.library.visible_playlists()
    }

    pub fn visible_recent_tracks(&self) -> Vec<&Track> {
        self.state
            .recent_tracks()
            .into_iter()
            .filter(|track| self.state.library.is_track_visible(track.id))
            .collect()
    }

    pub fn recent_page_tracks(&self) -> Vec<&Track> {
        let ids = self
            .recent_view_ids
            .as_deref()
            .unwrap_or(&self.state.library.recent_ids);
        ids.iter()
            .filter_map(|id| self.state.library.track(*id))
            .filter(|track| self.state.library.is_track_visible(track.id))
            .collect()
    }

    pub fn visible_favorites(&self) -> Vec<&Track> {
        self.state
            .favorites()
            .into_iter()
            .filter(|track| self.state.library.is_track_visible(track.id))
            .collect()
    }

    pub fn playlist_tracks(&self, id: &PlaylistId) -> Vec<&Track> {
        self.state
            .playlist(id)
            .map(|playlist| {
                playlist
                    .track_ids
                    .iter()
                    .filter(|track_id| self.state.library.is_track_visible(**track_id))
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
            .filter(|track_id| self.state.library.is_track_visible(**track_id))
            .filter_map(|track_id| self.state.library.track(*track_id))
            .collect()
    }

    pub fn search_tracks(&self) -> Vec<Track> {
        let results = self.state.search(&self.query, SearchFilter::Tracks);
        results
            .track_ids
            .into_iter()
            .filter(|id| !self.search_materialized_online_ids.contains(id))
            .filter(|id| self.state.library.is_track_visible(*id))
            .filter_map(|id| {
                self.state
                    .library
                    .track(id)
                    .map(track_for_display)
            })
            .collect()
    }

    pub fn active_track_id(&self) -> Option<TrackId> {
        self.state.playback.current_id()
    }

    pub fn is_track_active(&self, id: TrackId) -> bool {
        self.state.playback.current_id() == Some(id)
    }

    pub fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_search(window, true, cx);
    }

    pub fn local_tracks(&self) -> Vec<&Track> {
        self.state
            .library
            .visible_tracks()
            .into_iter()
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
            .visible_tracks()
            .into_iter()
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
        let total_ms = playlist
            .track_ids
            .iter()
            .filter(|track_id| self.state.library.is_track_visible(**track_id))
            .filter_map(|track_id| self.state.library.track(*track_id))
            .fold(0u32, |total, track| {
                total.saturating_add(track.duration_ms)
            });
        format_total_duration(self.locale, total_ms)
    }

    pub const fn theme_label_key(theme: ThemeId) -> MessageKey {
        match theme {
            ThemeId::AuroraGlass => MessageKey::ThemeAurora,
            ThemeId::NeonPulse => MessageKey::ThemeNeon,
            ThemeId::VinylAtelier => MessageKey::ThemeVinyl,
            ThemeId::EditorialMono => MessageKey::ThemeEditorial,
        }
    }

    pub fn repeat_label_key(&self) -> MessageKey {
        if self.state.playback.shuffle {
            return MessageKey::PlayerShuffle;
        }
        match self.state.playback.repeat {
            RepeatMode::Off => MessageKey::PlayerRepeatOff,
            RepeatMode::All => MessageKey::PlayerRepeatAll,
            RepeatMode::One => MessageKey::PlayerRepeatOne,
        }
    }

    pub fn navigate(&mut self, route: Route, window: &mut Window, cx: &mut Context<Self>) {
        if route != Route::Search {
            self.leave_search_for_navigation(window, cx);
        }
        self.navigate_internal(route, cx);
    }

    fn navigate_internal(&mut self, route: Route, cx: &mut Context<Self>) {
        self.reset_selection_for_navigation();
        self.state.navigate(route);
        self.sync_search_online_tracks_for_route();
        sync_recent_view_snapshot(
            self.state.route,
            &self.state.library.recent_ids,
            &mut self.recent_view_ids,
        );
        self.sync_online_cache_view();
        cx.notify();
    }

    fn leave_search_for_navigation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.route != Route::Search {
            return;
        }
        self.clear_search_input(window, cx);
        self.exit_search_state(cx);
    }

    fn enter_search(&mut self, cx: &mut Context<Self>) {
        if self.state.route == Route::Search {
            return;
        }
        self.reset_selection_for_navigation();
        self.state.navigate(Route::Search);
        self.sync_search_online_tracks_for_route();
        sync_recent_view_snapshot(
            self.state.route,
            &self.state.library.recent_ids,
            &mut self.recent_view_ids,
        );
        self.sync_online_cache_view();
        cx.notify();
    }

    fn exit_search_state(&mut self, cx: &mut Context<Self>) {
        if self.state.route != Route::Search {
            return;
        }
        self.reset_selection_for_navigation();
        self.state.exit_search();
        self.reset_online_search();
        self.query.clear();
        self.search_source = SearchSource::Online;
        self.sync_search_online_tracks_for_route();
        sync_recent_view_snapshot(
            self.state.route,
            &self.state.library.recent_ids,
            &mut self.recent_view_ids,
        );
        self.sync_online_cache_view();
        cx.notify();
    }

    fn clear_search_input(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.search_input.update(cx, |input, cx| input.clear(window, cx));
        self.query.clear();
    }

    pub fn close_search(
        &mut self,
        window: &mut Window,
        focus_search_input: bool,
        cx: &mut Context<Self>,
    ) {
        if self.state.route != Route::Search {
            return;
        }
        self.clear_search_input(window, cx);
        self.exit_search_state(cx);
        if focus_search_input {
            self.search_input
                .update(cx, |input, cx| input.focus(window, cx));
        }
    }

    pub fn open_playlist(&mut self, id: PlaylistId, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_search_for_navigation(window, cx);
        self.reset_selection_for_navigation();
        self.state.open_playlist(id);
        self.sync_search_online_tracks_for_route();
        sync_recent_view_snapshot(
            self.state.route,
            &self.state.library.recent_ids,
            &mut self.recent_view_ids,
        );
        self.sync_online_cache_view();
        cx.notify();
    }

    pub fn toggle_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_search_for_navigation(window, cx);
        self.reset_selection_for_navigation();
        self.state.toggle_settings();
        self.sync_search_online_tracks_for_route();
        sync_recent_view_snapshot(
            self.state.route,
            &self.state.library.recent_ids,
            &mut self.recent_view_ids,
        );
        self.sync_online_cache_view();
        cx.notify();
    }

    pub fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.route == Route::Search {
            self.close_search(window, false, cx);
            return;
        }
        self.reset_selection_for_navigation();
        self.state.back();
        self.sync_search_online_tracks_for_route();
        sync_recent_view_snapshot(
            self.state.route,
            &self.state.library.recent_ids,
            &mut self.recent_view_ids,
        );
        self.sync_online_cache_view();
        cx.notify();
    }

    pub fn forward(&mut self, cx: &mut Context<Self>) {
        self.reset_selection_for_navigation();
        self.state.forward();
        self.sync_search_online_tracks_for_route();
        sync_recent_view_snapshot(
            self.state.route,
            &self.state.library.recent_ids,
            &mut self.recent_view_ids,
        );
        self.sync_online_cache_view();
        cx.notify();
    }

    fn reset_selection_for_navigation(&mut self) {
        self.selected_track_ids.clear();
        self.selection_anchor = None;
        self.context_menu = None;
    }

    pub(crate) fn begin_scrollbar_drag(
        &mut self,
        handle: ScrollHandle,
        track_top: f32,
        track_height: f32,
        thumb_height: f32,
        pointer_y: f32,
        cx: &mut Context<Self>,
    ) {
        let max_scroll = f32::from(handle.max_offset().y).max(0.0);
        let current = (-f32::from(handle.offset().y)).clamp(0.0, max_scroll);
        let travel = (track_height - thumb_height).max(0.0);
        let thumb_top = if max_scroll > 0.0 && travel > 0.0 {
            (current / max_scroll) * travel
        } else {
            0.0
        };
        let local_y = pointer_y - track_top;
        let grab_offset = if local_y >= thumb_top && local_y <= thumb_top + thumb_height {
            local_y - thumb_top
        } else {
            thumb_height / 2.0
        };
        self.scrollbar_drag = Some(ScrollbarDragState {
            handle,
            track_top,
            track_height,
            thumb_height,
            grab_offset,
        });
        self.drag_scrollbar_to(pointer_y, cx);
    }

    pub(crate) fn drag_scrollbar_to(&mut self, pointer_y: f32, cx: &mut Context<Self>) {
        let Some(drag) = self.scrollbar_drag.clone() else {
            return;
        };
        let max_scroll = f32::from(drag.handle.max_offset().y).max(0.0);
        let travel = (drag.track_height - drag.thumb_height).max(0.0);
        let thumb_top = (pointer_y - drag.track_top - drag.grab_offset).clamp(0.0, travel);
        let ratio = if travel > 0.0 {
            thumb_top / travel
        } else {
            0.0
        };
        drag.handle
            .set_offset(point(px(0.0), px(-(ratio * max_scroll))));
        cx.notify();
    }

    pub(crate) fn end_scrollbar_drag(&mut self, cx: &mut Context<Self>) {
        if self.scrollbar_drag.take().is_some() {
            cx.notify();
        }
    }

    pub fn play_track(&mut self, id: TrackId, cx: &mut Context<Self>) {
        if self.state.library.track(id).is_none() || !self.state.library.is_track_visible(id) {
            return;
        }
        self.state.play_track(id);
        self.auto_skipped_tracks.clear();
        if self.prepare_track_playback_inner(id, true, cx) {
            self.apply_playback_to_engine();
        } else {
            self.auto_skip_track(id, cx);
        }
        cx.notify();
    }

    pub fn play_playlist(&mut self, id: PlaylistId, start: usize, cx: &mut Context<Self>) {
        let visible_ids = self
            .state
            .playlist(&id)
            .map(|playlist| {
                playlist
                    .track_ids
                    .iter()
                    .copied()
                    .filter(|track_id| {
                        self.state.library.is_track_visible(*track_id)
                            && self.state.library.track(*track_id).is_some()
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if visible_ids.is_empty() {
            return;
        }
        self.state.play_playlist(&id, start);
        self.auto_skipped_tracks.clear();
        self.prepare_current_or_skip(cx);
        cx.notify();
    }

    pub fn play_playlist_track(
        &mut self,
        id: PlaylistId,
        track_id: TrackId,
        cx: &mut Context<Self>,
    ) {
        let Some(playlist) = self.state.playlist(&id) else {
            return;
        };
        if !playlist.track_ids.contains(&track_id) || !self.state.library.is_track_visible(track_id)
        {
            return;
        }
        let visible_index = playlist
            .track_ids
            .iter()
            .filter(|candidate| {
                self.state.library.is_track_visible(**candidate)
                    && self.state.library.track(**candidate).is_some()
            })
            .position(|candidate| *candidate == track_id)
            .unwrap_or(0);
        self.play_playlist(id, visible_index, cx);
    }

    /// Activate a row inside the queue drawer, keeping the existing queue and
    /// context playlist while routing playback through the same guarded path as
    /// the rest of the UI.
    pub fn activate_queue_index(
        &mut self,
        track_id: TrackId,
        track_index: usize,
        cx: &mut Context<Self>,
    ) {
        let queue = self.state.playback.queue.clone();
        let raw_index = queue
            .iter()
            .enumerate()
            .filter(|(_, id)| {
                self.state.library.is_track_visible(**id) && self.state.library.track(**id).is_some()
            })
            .nth(track_index)
            .and_then(|(raw_index, id)| (*id == track_id).then_some(raw_index));
        let Some(raw_index) = raw_index else {
            return;
        };
        if self.state.playback.current_id() == Some(track_id) {
            self.toggle_playback(cx);
            return;
        }
        let context = self.state.playback.context_playlist.clone();
        self.state.playback.set_queue(queue, raw_index, context);
        self.auto_skipped_tracks.clear();
        self.prepare_current_or_skip(cx);
        cx.notify();
    }

    /// Remove one visible row from the playback queue without touching any
    /// source file or playlist. Removing the current row advances to the next
    /// available queue item.
    pub fn remove_queue_track(
        &mut self,
        track_id: TrackId,
        visible_index: usize,
        cx: &mut Context<Self>,
    ) {
        let queue = self.state.playback.queue.clone();
        let raw_index = queue
            .iter()
            .enumerate()
            .filter(|(_, id)| {
                self.state.library.is_track_visible(**id) && self.state.library.track(**id).is_some()
            })
            .nth(visible_index)
            .and_then(|(raw_index, id)| (*id == track_id).then_some(raw_index));
        let Some(raw_index) = raw_index else {
            return;
        };
        let old_current = self.state.playback.current_id();
        let was_playing = self.state.playback.is_playing;
        if !self.state.playback.remove_queue_index(raw_index) {
            return;
        }
        let new_current = self.state.playback.current_id();
        if new_current != old_current {
            if was_playing && self.state.playback.is_playing && new_current.is_some() {
                self.auto_skipped_tracks.clear();
                self.prepare_current_or_skip(cx);
            } else {
                self.apply_playback_to_engine();
            }
        } else if new_current.is_none() {
            self.apply_playback_to_engine();
        }
        cx.notify();
    }

    pub fn clear_playback_queue(&mut self, cx: &mut Context<Self>) {
        if self.state.playback.queue.is_empty() {
            return;
        }
        self.state.playback.clear_queue();
        self.auto_skipped_tracks.clear();
        self.apply_playback_to_engine();
        cx.notify();
    }

    pub fn toggle_playback(&mut self, cx: &mut Context<Self>) {
        if !self.state.playback.is_playing {
            self.state.toggle_current_playback();
            self.auto_skipped_tracks.clear();
            self.prepare_current_or_skip(cx);
        } else {
            self.state.toggle_current_playback();
            self.apply_playback_to_engine();
        }
        cx.notify();
    }

    pub fn next_track(&mut self, cx: &mut Context<Self>) {
        self.auto_skipped_tracks.clear();
        self.state.next_track();
        self.finish_track_change(cx);
    }

    pub fn previous_track(&mut self, cx: &mut Context<Self>) {
        self.auto_skipped_tracks.clear();
        self.state.previous_track();
        self.finish_track_change(cx);
    }

    fn finish_track_change(&mut self, cx: &mut Context<Self>) {
        self.prepare_current_or_skip(cx);
        cx.notify();
    }

    fn prepare_current_or_skip(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.state.playback.current_id() {
            self.ensure_local_lyrics(id, cx);
        }
        if !self.state.playback.is_playing {
            self.apply_playback_to_engine();
            return;
        }
        let Some(id) = self.state.playback.current_id() else {
            self.apply_playback_to_engine();
            return;
        };
        if self.prepare_track_playback_inner(id, false, cx) {
            self.apply_playback_to_engine();
        } else {
            self.auto_skip_track(id, cx);
        }
    }

    fn auto_skip_track(&mut self, failed_id: TrackId, cx: &mut Context<Self>) -> bool {
        if self.state.playback.current_id() != Some(failed_id)
            || !self.state.playback.is_playing
        {
            return false;
        }
        if !self.auto_skipped_tracks.insert(failed_id) {
            self.stop_after_skipped(cx);
            return false;
        }
        loop {
            let before = self.state.playback.current_id();
            self.state.next_track_automatic();
            let Some(next) = self.state.playback.current_id() else {
                self.stop_after_skipped(cx);
                return false;
            };
            if Some(next) == before || self.auto_skipped_tracks.contains(&next) {
                self.stop_after_skipped(cx);
                return false;
            }
            if self.audio_error.is_some() {
                self.stop_after_skipped(cx);
                return false;
            }
            if self.prepare_track_playback_inner(next, false, cx) {
                self.apply_playback_to_engine();
                return true;
            }
            self.auto_skipped_tracks.insert(next);
        }
    }

    fn stop_after_skipped(&mut self, cx: &mut Context<Self>) {
        self.state.playback.is_playing = false;
        self.apply_playback_to_engine();
        self.notify_key_kind(MessageKey::ToastNoPlayableTrack, ToastKind::Error, cx);
    }

    /// Validate a track before handing it to the engine. Every playable track
    /// needs an online metadata record or a local file with a working output
    /// device; there is no simulated playback fallback.
    fn prepare_track_playback_inner(
        &mut self,
        id: TrackId,
        notify: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.online_tracks.contains_key(&id)
            && let Some(source) = self
                .state
                .library
                .local_sources
                .iter()
                .find(|source| {
                    source.track_id == id
                        && source.cached
                        && !source.provider_id.is_empty()
                        && !source.remote_id.is_empty()
                        && !cached_audio_ready(Path::new(&source.path))
                })
                .cloned()
            && self.reopen_missing_cached_source(id, &source).is_some()
        {
            return self.prepare_track_playback_inner(id, notify, cx);
        }
        if let Some(meta) = self.online_tracks.get(&id).cloned() {
            self.missing_tracks.remove(&id);
            let cache_dir = self.online_cache_dir();
            if let Some(cache_path) =
                storage::existing_online_cache_path(&cache_dir, &meta.provider_id, &meta.remote_id)
                    .filter(|path| cached_audio_ready(path))
            {
                self.promote_online_track_to_cache(id, &meta, cache_path);
                if !self.ensure_playback_engine() {
                    if notify {
                        self.notify_key_kind(
                            MessageKey::ToastAudioUnavailable,
                            ToastKind::Error,
                            cx,
                        );
                    }
                    return false;
                }
                return true;
            }
            self.start_online_metadata_jobs(id, &meta);
            if !self.ensure_playback_engine() {
                if notify {
                    self.notify_key_kind(MessageKey::ToastAudioUnavailable, ToastKind::Error, cx);
                }
                return false;
            }
            self.start_online_audio_download(id, &meta, notify, cx)
        } else {
            let Some(path) = self.state.library.source_path(id).map(PathBuf::from) else {
                if self
                    .state
                    .library
                    .track(id)
                    .is_some_and(|track| !track.local)
                {
                    self.start_orphan_online_recovery(id);
                } else if notify {
                    self.notify_key_kind(MessageKey::ToastPlaybackNoSource, ToastKind::Error, cx);
                }
                return false;
            };
            if !path.exists() {
                self.missing_tracks.insert(id);
                if notify {
                    self.notify_key_kind(MessageKey::ToastPlaybackMissingFile, ToastKind::Error, cx);
                }
                return false;
            }
            self.missing_tracks.remove(&id);
            self.ensure_local_lyrics(id, cx);
            if !self.ensure_playback_engine() {
                if notify {
                    self.notify_key_kind(MessageKey::ToastAudioUnavailable, ToastKind::Error, cx);
                }
                return false;
            }
            true
        }
    }

    fn playback_path_for(&self, track_id: TrackId) -> Option<PathBuf> {
        if let Some(path) = self.online_audio_paths.get(&track_id) {
            if path.exists() {
                return Some(path.clone());
            }
        }
        self.state
            .library
            .source_path(track_id)
            .map(PathBuf::from)
    }

    fn start_online_audio_download(
        &mut self,
        track_id: TrackId,
        meta: &OnlineTrackMeta,
        notify: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.online_pending_audio.contains(&track_id) {
            return true;
        }
        let cache_dir = self.online_cache_dir();
        if let Some(existing) =
            storage::existing_online_cache_path(&cache_dir, &meta.provider_id, &meta.remote_id)
                .filter(|existing| cached_audio_ready(existing))
        {
            self.promote_online_track_to_cache(track_id, meta, existing);
            return true;
        }
        let Some(provider) = self
            .providers
            .providers()
            .iter()
            .find(|provider| provider.id() == meta.provider_id)
            .cloned()
        else {
            if notify {
                let message = trf(
                    self.locale,
                    MessageKey::ToastOnlinePlaybackFailed,
                    &[(
                        "message",
                        &provider_error_message(self.locale, ProviderErrorCode::NotFound)
                            .to_string(),
                    )],
                );
                self.notify_toast_kind(message, ToastKind::Error, cx);
            }
            return false;
        };
        self.online_pending_audio.insert(track_id);
        self.operations
            .begin(OperationKind::OnlineAudio(track_id));
        let tx = self.online_job_tx.clone();
        let meta = meta.clone();
        let outcome_meta = meta.clone();
        let spawn_result = std::thread::Builder::new()
            .name("x-music-online-audio".into())
            .spawn(move || {
                let download_stream = StreamWait::new();
                let result = (|| -> ProviderResult<PathBuf> {
                    let resolved = provider.resolve_stream_with_info(
                        &meta.remote_id,
                        &meta.info,
                        Some("320k"),
                    )?;
                    if resolved.drm {
                        return Err(x_music_engine::ProviderError::new(
                            ProviderErrorCode::NotSupported,
                            "drm protected stream",
                        ));
                    }
                    let extension =
                        audio_extension_from_url(&resolved.url, resolved.quality.as_deref());
                    let path = storage::online_cache_path_with_extension(
                        &cache_dir,
                        &meta.provider_id,
                        &meta.remote_id,
                        extension,
                    );
                    let mut announced = false;
                    let progress_tx = tx.clone();
                    let progress_path = path.clone();
                    let progress_stream = download_stream.clone();
                    download_url_to_file_streaming(
                        &resolved.url,
                        &path,
                        &download_stream,
                        |written, _total| {
                            if !announced && written >= STREAM_START_BYTES {
                                announced = true;
                                let _ = progress_tx.send(OnlineJobOutcome::AudioStreaming {
                                    track_id,
                                    path: progress_path.clone(),
                                    stream: progress_stream.clone(),
                                });
                            }
                        },
                    )?;
                    Ok(path)
                })();
                let _ = tx.send(OnlineJobOutcome::AudioReady {
                    track_id,
                    meta: outcome_meta,
                    result,
                    notify_error: notify,
                });
            });
        if spawn_result.is_err() {
            self.online_pending_audio.remove(&track_id);
            self.operations
                .finish(OperationKind::OnlineAudio(track_id));
            if notify {
                let locale = self.locale;
                let message = trf(
                    locale,
                    MessageKey::ToastOnlinePlaybackFailed,
                    &[(
                        "message",
                        &provider_error_message(locale, ProviderErrorCode::Unavailable)
                            .to_string(),
                    )],
                );
                self.notify_toast_kind(message, ToastKind::Error, cx);
            }
            return false;
        }
        true
    }

    fn ensure_local_lyrics(&mut self, track_id: TrackId, cx: &mut Context<Self>) {
        if self.online_tracks.contains_key(&track_id) {
            return;
        }
        let Some(track) = self.state.library.track(track_id).cloned() else {
            return;
        };
        if !track.lyrics.is_empty() {
            return;
        }
        let Some((source_path, source_start_ms)) = self
            .state
            .library
            .local_sources
            .iter()
            .find(|source| source.track_id == track_id)
            .map(|source| (source.path.clone(), source.start_ms))
        else {
            return;
        };
        let cached = cached_local_lyrics(&source_path, source_start_ms, track.duration_ms);
        if !cached.is_empty() {
            if let Some(track) = self
                .state
                .library
                .tracks
                .iter_mut()
                .find(|track| track.id == track_id)
                && track.lyrics.is_empty()
            {
                track.lyrics = cached;
            }
            cx.notify();
            return;
        }
        if self.local_lyrics_loaded.contains(&track_id) {
            return;
        }
        let Some(provider) = self
            .providers
            .providers()
            .iter()
            .find(|provider| {
                provider.capabilities().search_tracks
                    && provider.capabilities().lyrics
                    && self.provider_enabled(provider.id())
            })
            .cloned()
        else {
            return;
        };
        self.local_lyrics_loaded.insert(track_id);
        let title = track.title.clone();
        let artist = track.artist.clone();
        let album = track.album.clone();
        let duration_ms = track.duration_ms;
        let tx = self.online_job_tx.clone();
        let spawned = std::thread::Builder::new()
            .name("x-music-local-lyrics".into())
            .spawn(move || {
                let query = match (title.trim().is_empty(), artist.trim().is_empty()) {
                    (false, false) => format!("{} {}", title.trim(), artist.trim()),
                    (false, true) => title.trim().to_owned(),
                    _ => String::new(),
                };
                let result = if query.is_empty() {
                    Err(ProviderError::new(
                        ProviderErrorCode::NotFound,
                        "missing track metadata",
                    ))
                } else {
                    let request = ProviderSearchRequest::new(query, 6);
                    provider.search(&request).and_then(|page| {
                        let candidate = select_best_lyric_candidate(
                            &title,
                            &artist,
                            &album,
                            duration_ms,
                            &page.tracks,
                        )
                        .ok_or_else(|| {
                            ProviderError::new(
                                ProviderErrorCode::NotFound,
                                "no matching online track",
                            )
                        })?;
                        let info = ProviderTrackInfo::from(candidate);
                        provider.fetch_lyrics_with_info(&candidate.id, &info)
                    })
                };
                let _ = tx.send(OnlineJobOutcome::LyricsReady { track_id, result });
            });
        if spawned.is_err() {
            self.local_lyrics_loaded.remove(&track_id);
        }
    }

    fn start_online_metadata_jobs(&mut self, track_id: TrackId, meta: &OnlineTrackMeta) {
        let Some(provider) = self
            .providers
            .providers()
            .iter()
            .find(|provider| provider.id() == meta.provider_id)
            .cloned()
        else {
            return;
        };
        if !self.online_lyrics_loaded.contains(&track_id) {
            self.online_lyrics_loaded.insert(track_id);
            let tx = self.online_job_tx.clone();
            let provider = provider.clone();
            let remote_id = meta.remote_id.clone();
            let info = meta.info.clone();
            let spawned = std::thread::Builder::new()
                .name("x-music-online-lyrics".into())
                .spawn(move || {
                    let result = provider.fetch_lyrics_with_info(&remote_id, &info);
                    let _ = tx.send(OnlineJobOutcome::LyricsReady { track_id, result });
                });
            if spawned.is_err() {
                self.online_lyrics_loaded.remove(&track_id);
            }
        }
        if !self.online_cover_loaded.contains(&track_id) {
            self.online_cover_loaded.insert(track_id);
            let tx = self.online_job_tx.clone();
            let remote_id = meta.remote_id.clone();
            let info = meta.info.clone();
            let spawned = std::thread::Builder::new()
                .name("x-music-online-cover".into())
                .spawn(move || {
                    let result = (|| -> ProviderResult<PathBuf> {
                        let data = provider.fetch_cover_with_info(&remote_id, &info, 512)?;
                        if data.is_empty() {
                            return Err(x_music_engine::ProviderError::new(
                                ProviderErrorCode::InvalidResponse,
                                "empty cover",
                            ));
                        }
                        let cover = CoverArt {
                            mime: String::new(),
                            data,
                        };
                        let dir = storage::default_cover_cache_dir();
                        save_cover_to_cache(&cover, &dir).ok_or_else(|| {
                            x_music_engine::ProviderError::new(
                                ProviderErrorCode::InvalidResponse,
                                "invalid cover",
                            )
                        })
                    })();
                    let _ = tx.send(OnlineJobOutcome::CoverReady { track_id, result });
                });
            if spawned.is_err() {
                self.online_cover_loaded.remove(&track_id);
            }
        }
    }

    fn poll_online_jobs(&mut self, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        while let Ok(outcome) = self.online_job_rx.try_recv() {
            changed = true;
            match outcome {
                OnlineJobOutcome::AudioStreaming {
                    track_id,
                    path,
                    stream,
                } => {
                    let current = self.state.playback.current_id() == Some(track_id);
                    if current
                        && self.state.playback.is_playing
                        && path.is_file()
                        && can_probe_audio(&path)
                    {
                        self.online_streams.insert(track_id, stream);
                        self.online_audio_paths.insert(track_id, path);
                        if self.ensure_playback_engine() {
                            self.apply_playback_to_engine();
                        }
                        cx.notify();
                    }
                }
                OnlineJobOutcome::AudioReady {
                    track_id,
                    meta,
                    result,
                    notify_error,
                } => {
                    self.online_pending_audio.remove(&track_id);
                    self.online_background_active.remove(&track_id);
                    self.operations
                        .finish(OperationKind::OnlineAudio(track_id));
                    match result {
                        Ok(path) => {
                            self.online_streams.remove(&track_id);
                            self.promote_online_track_to_cache(track_id, &meta, path);
                            self.online_track_lookup.insert(
                                (meta.provider_id.clone(), meta.remote_id.clone()),
                                track_id,
                            );
                            let is_current = self.state.playback.current_id() == Some(track_id);
                            if is_current && self.state.playback.is_playing {
                                self.ensure_playback_engine();
                                self.apply_playback_to_engine();
                            }
                            cx.notify();
                        }
                        Err(error) => {
                            self.online_streams.remove(&track_id);
                            self.online_audio_paths.remove(&track_id);
                            let was_playing_current = self.state.playback.current_id()
                                == Some(track_id)
                                && self.state.playback.is_playing;
                            if was_playing_current && self.auto_skip_track(track_id, cx) {
                                cx.notify();
                                continue;
                            }
                            if notify_error {
                                let message = trf(
                                    self.locale,
                                    MessageKey::ToastOnlinePlaybackFailed,
                                    &[(
                                        "message",
                                        &provider_error_message(self.locale, error.code),
                                    )],
                                );
                                self.notify_toast_kind(message, ToastKind::Error, cx);
                                if self.state.playback.current_id() == Some(track_id) {
                                    self.state.playback.is_playing = false;
                                }
                            }
                        }
                    }
                }
                OnlineJobOutcome::LyricsReady { track_id, result } => {
                    let local_track = self.state.library.is_local_source_track(track_id);
                    match result {
                        Ok(lyrics) => {
                            let Some(duration_ms) = self
                                .state
                                .library
                                .track(track_id)
                                .map(|track| track.duration_ms)
                            else {
                                if local_track {
                                    self.local_lyrics_loaded.remove(&track_id);
                                } else {
                                    self.online_lyrics_loaded.remove(&track_id);
                                }
                                continue;
                            };
                            let converted = convert_online_lyrics(lyrics.clone(), duration_ms);
                            if converted.is_empty() {
                                if local_track {
                                    self.local_lyrics_loaded.remove(&track_id);
                                } else {
                                    self.online_lyrics_loaded.remove(&track_id);
                                }
                                continue;
                            }
                            if local_track {
                                if let Some((path, start_ms)) = self
                                    .state
                                    .library
                                    .local_sources
                                    .iter()
                                    .find(|source| source.track_id == track_id)
                                    .map(|source| (source.path.clone(), source.start_ms))
                                {
                                    let _ = storage::save_cached_lyrics(
                                        Path::new(&path),
                                        start_ms,
                                        &lyrics.lyric,
                                        lyrics.translation.as_deref(),
                                    );
                                }
                                if let Some(track) = self
                                    .state
                                    .library
                                    .tracks
                                    .iter_mut()
                                    .find(|track| track.id == track_id)
                                    && track.lyrics.is_empty()
                                {
                                    track.lyrics = converted;
                                }
                                self.local_lyrics_loaded.remove(&track_id);
                            } else if let Some(track) = self
                                .state
                                .library
                                .tracks
                                .iter_mut()
                                .find(|track| track.id == track_id)
                            {
                                track.lyrics = converted;
                            }
                            cx.notify();
                        }
                        Err(_) => {
                            if local_track {
                                self.local_lyrics_loaded.remove(&track_id);
                            } else {
                                self.online_lyrics_loaded.remove(&track_id);
                            }
                        }
                    }
                }
                OnlineJobOutcome::CoverReady { track_id, result } => {
                    if let Ok(path) = result {
                        let cover_path = path.to_string_lossy().into_owned();
                        self.local_covers.insert(track_id, path.clone());
                        self.online_covers.insert(track_id, path);
                        if let Some(source) = self
                            .state
                            .library
                            .local_sources
                            .iter_mut()
                            .find(|source| source.track_id == track_id)
                        {
                            source.cover_path = Some(cover_path);
                        }
                        cx.notify();
                    } else {
                        self.online_cover_loaded.remove(&track_id);
                    }
                }
                OnlineJobOutcome::RecoveredOnlineTrack {
                    track_id,
                    provider_id,
                    result,
                } => {
                    self.recovering_online_tracks.remove(&track_id);
                    if let Ok(candidate) = result
                        && self.state.library.track(track_id).is_some()
                    {
                        self.online_track_lookup.insert(
                            (provider_id.clone(), candidate.id.clone()),
                            track_id,
                        );
                        self.remember_online_source(
                            track_id,
                            &provider_id,
                            &candidate.id,
                        );
                        self.online_tracks.insert(
                            track_id,
                            OnlineTrackMeta {
                                provider_id,
                                remote_id: candidate.id.clone(),
                                info: ProviderTrackInfo::from(&candidate),
                            },
                        );
                        if self.should_cache_online_track(track_id) {
                            self.queue_online_cache_download(track_id, cx);
                        }
                        cx.notify();
                    }
                }
            }
        }
        self.pump_online_background_downloads(cx);
        changed
    }

    fn should_cache_online_track(&self, track_id: TrackId) -> bool {
        self.state.library.track(track_id).is_some_and(|track| track.liked)
            || self
                .state
                .library
                .playlists
                .iter()
                .any(|playlist| playlist.track_ids.contains(&track_id))
            || self.state.playback.current_id() == Some(track_id)
    }

    fn is_online_backed_track(&self, track_id: TrackId) -> bool {
        self.online_tracks.contains_key(&track_id)
            || self
                .state
                .library
                .online_sources
                .iter()
                .any(|source| source.track_id == track_id)
            || self.state.library.local_sources.iter().any(|source| {
                source.track_id == track_id
                    && source.cached
                    && !source.provider_id.is_empty()
                    && !source.remote_id.is_empty()
            })
            || self
                .state
                .library
                .track(track_id)
                .is_some_and(|track| !track.local)
    }

    fn queue_saved_online_downloads(&mut self, cx: &mut Context<Self>) {
        let mut seen = HashSet::new();
        let candidates: Vec<TrackId> = self
            .state
            .library
            .tracks
            .iter()
            .filter(|track| track.liked)
            .map(|track| track.id)
            .chain(
                self.state
                    .library
                    .playlists
                    .iter()
                    .flat_map(|playlist| playlist.track_ids.iter().copied()),
            )
            .filter(|track_id| seen.insert(*track_id))
            .collect();
        for track_id in candidates {
            if self.is_online_backed_track(track_id) {
                self.queue_online_cache_download(track_id, cx);
            }
        }
    }

    fn queue_online_cache_download(&mut self, track_id: TrackId, cx: &mut Context<Self>) {
        if !self.is_online_backed_track(track_id) || !self.should_cache_online_track(track_id) {
            return;
        }
        if self.online_pending_audio.contains(&track_id)
            || self.online_background_active.contains(&track_id)
            || self.online_background_queue.contains(&track_id)
        {
            return;
        }
        if self.state.library.local_sources.iter().any(|source| {
            source.track_id == track_id
                && source.cached
                && !source.provider_id.is_empty()
                && !source.remote_id.is_empty()
                && cached_audio_ready(Path::new(&source.path))
        }) {
            return;
        }
        self.online_background_queue.push_back(track_id);
        self.pump_online_background_downloads(cx);
    }

    fn pump_online_background_downloads(&mut self, cx: &mut Context<Self>) {
        while self.online_background_active.len() < MAX_BACKGROUND_ONLINE_DOWNLOADS {
            let Some(track_id) = self.online_background_queue.pop_front() else {
                break;
            };
            if !self.should_cache_online_track(track_id) || !self.is_online_backed_track(track_id) {
                continue;
            }
            if self.online_pending_audio.contains(&track_id)
                || self.online_background_active.contains(&track_id)
            {
                continue;
            }
            if let Some(source) = self
                .state
                .library
                .local_sources
                .iter()
                .find(|source| {
                    source.track_id == track_id
                        && source.cached
                        && !source.provider_id.is_empty()
                        && !source.remote_id.is_empty()
                })
                .cloned()
            {
                if cached_audio_ready(Path::new(&source.path)) {
                    continue;
                }
                if let Some(meta) = self.reopen_missing_cached_source(track_id, &source) {
                    if self.start_online_audio_download(track_id, &meta, false, cx)
                        && self.online_pending_audio.contains(&track_id)
                    {
                        self.online_background_active.insert(track_id);
                    }
                }
                continue;
            }
            if let Some(meta) = self.online_tracks.get(&track_id).cloned() {
                if self.start_online_audio_download(track_id, &meta, false, cx)
                    && self.online_pending_audio.contains(&track_id)
                {
                    self.online_background_active.insert(track_id);
                }
                continue;
            }
            if self
                .state
                .library
                .track(track_id)
                .is_some_and(|track| !track.local)
            {
                self.start_orphan_online_recovery(track_id);
            }
        }
    }

    fn reopen_missing_cached_source(
        &mut self,
        track_id: TrackId,
        source: &LocalSource,
    ) -> Option<OnlineTrackMeta> {
        if source.provider_id.is_empty() || source.remote_id.is_empty() {
            return None;
        }
        let track = self
            .state
            .library
            .tracks
            .iter_mut()
            .find(|track| track.id == track_id)?;
        track.local = false;
        let info = ProviderTrackInfo {
            title: track.title.clone(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            duration_ms: u64::from(track.duration_ms),
            cover_url: None,
        };
        let meta = OnlineTrackMeta {
            provider_id: source.provider_id.clone(),
            remote_id: source.remote_id.clone(),
            info,
        };
        self.state
            .library
            .local_sources
            .retain(|entry| entry.track_id != track_id);
        self.local_covers.remove(&track_id);
        self.online_covers.remove(&track_id);
        self.online_cover_loaded.remove(&track_id);
        self.missing_tracks.remove(&track_id);
        self.remember_online_source(track_id, &meta.provider_id, &meta.remote_id);
        self.online_track_lookup.insert(
            (meta.provider_id.clone(), meta.remote_id.clone()),
            track_id,
        );
        self.online_tracks.insert(track_id, meta.clone());
        Some(meta)
    }

    /// Turn a downloaded online track into a persisted local source. Once
    /// promoted, playback and UI cover/lyrics lookup no longer need the
    /// provider or network, and later scans keep the cached file.
    fn promote_online_track_to_cache(
        &mut self,
        track_id: TrackId,
        meta: &OnlineTrackMeta,
        path: PathBuf,
    ) {
        let Some(track) = self
            .state
            .library
            .tracks
            .iter_mut()
            .find(|track| track.id == track_id)
        else {
            return;
        };
        track.local = true;
        track.source_start_ms = 0;
        track.format = format_for_audio_path(&path);
        let cover_path = self
            .online_covers
            .get(&track_id)
            .or_else(|| self.local_covers.get(&track_id))
            .map(|path| path.to_string_lossy().into_owned());
        let path = path.to_string_lossy().into_owned();
        self.state.library.local_sources.retain(|source| source.track_id != track_id);
        self.state.library.local_sources.push(LocalSource {
            track_id,
            path,
            start_ms: 0,
            cached: true,
            provider_id: meta.provider_id.clone(),
            remote_id: meta.remote_id.clone(),
            cover_path,
        });
        self.online_tracks.remove(&track_id);
        self.state
            .library
            .online_sources
            .retain(|source| source.track_id != track_id);
        self.online_audio_paths.remove(&track_id);
        self.online_streams.remove(&track_id);
        self.online_pending_audio.remove(&track_id);
        self.operations
            .finish(OperationKind::OnlineAudio(track_id));
        self.missing_tracks.remove(&track_id);
        self.refresh_online_cache_usage();
    }

    fn ensure_playback_engine(&mut self) -> bool {
        if self.playback_engine.is_some() {
            return true;
        }
        match PlaybackEngine::new() {
            Ok(engine) => {
                engine.set_volume(self.state.playback.volume.clamp(0.0, 1.0));
                engine.set_crossfade_ms(u32::from(self.state.library.settings.crossfade_ms));
                self.playback_engine = Some(engine);
                self.audio_error = None;
                true
            }
            Err(error) => {
                self.audio_error = Some(error.to_string());
                false
            }
        }
    }

    pub fn retry_audio_output(&mut self, cx: &mut Context<Self>) {
        if let Some(mut engine) = self.playback_engine.take() {
            engine.shutdown();
        }
        self.audio_error = None;
        if !self.ensure_playback_engine() {
            self.notify_key_kind(MessageKey::ToastAudioUnavailable, ToastKind::Error, cx);
            cx.notify();
            return;
        }
        if self.state.playback.current_id().is_some() {
            self.state.playback.is_playing = true;
            self.auto_skipped_tracks.clear();
            self.prepare_current_or_skip(cx);
        } else {
            self.apply_playback_to_engine();
        }
        self.notify_key_kind(MessageKey::ToastAudioReady, ToastKind::Success, cx);
    }

    pub fn seek_fraction(&mut self, fraction: f32, cx: &mut Context<Self>) {
        let Some(duration_ms) = self.state.current_track().map(|track| track.duration_ms) else {
            return;
        };
        self.state.playback.seek_fraction(fraction, duration_ms);
        self.seek_playback_engine(self.state.playback.position_ms);
        cx.notify();
    }

    pub fn open_external_link(&mut self, url: &str, cx: &mut Context<Self>) {
        if !crate::system::open_external_url(url) {
            self.notify_key_kind(MessageKey::ToastOpenLinkFailed, ToastKind::Error, cx);
        }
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

    pub fn online_cache_dir(&self) -> PathBuf {
        storage::online_cache_dir(self.state.library.settings.online_cache_dir.as_deref())
    }

    fn refresh_online_cache_usage(&mut self) {
        self.online_cache_bytes = storage::online_cache_size(&self.online_cache_dir());
    }

    fn sync_online_cache_view(&mut self) {
        if self.state.route == Route::Settings {
            self.refresh_online_cache_usage();
        }
    }

    pub fn request_confirm(
        &mut self,
        action: ConfirmAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.confirm_action.is_some() {
            return;
        }
        self.context_menu = None;
        self.remember_modal_return_focus(window, cx);
        self.confirm_action = Some(action);
        let cancel = self.modal_focus_handle(ModalFocusKey::ConfirmCancel, cx);
        window.focus(&cancel, cx);
        cx.notify();
    }

    pub fn cancel_pending_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.confirm_action.take().is_some() {
            self.restore_modal_focus(window, cx);
        }
    }

    pub fn confirm_pending_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(action) = self.confirm_action.take() else {
            return;
        };
        match action {
            ConfirmAction::DeleteLocalTracks(ids) => self.delete_local_tracks(&ids, cx),
            ConfirmAction::DeletePlaylist(id) => self.delete_playlist_now(&id, cx),
            ConfirmAction::ClearOnlineCache => self.clear_online_cache_now(cx),
        }
        self.restore_modal_focus(window, cx);
        cx.notify();
    }

    pub fn selected_local_track_ids(&self) -> Vec<TrackId> {
        self.selected_track_ids
            .iter()
            .copied()
            .filter(|id| {
                self.state
                    .library
                    .local_sources
                    .iter()
                    .any(|source| source.track_id == *id)
            })
            .collect()
    }

    pub(crate) fn is_cue_image_track(&self, id: TrackId) -> bool {
        let Some(source) = self
            .state
            .library
            .local_sources
            .iter()
            .find(|source| source.track_id == id)
        else {
            return false;
        };
        let path = Path::new(&source.path);
        x_music_engine::audio_file_has_cue_tracks(path)
            || source.start_ms > 0
            || self
                .state
                .library
                .local_sources
                .iter()
                .filter(|other| paths_equal(Path::new(&other.path), path))
                .count()
                > 1
    }

    pub fn request_delete_local_tracks(
        &mut self,
        ids: Vec<TrackId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut seen = HashSet::new();
        let ids: Vec<TrackId> = ids
            .into_iter()
            .filter(|id| {
                self.state
                    .library
                    .local_sources
                    .iter()
                    .any(|source| source.track_id == *id)
            })
            .filter(|id| seen.insert(*id))
            .collect();
        if ids.is_empty() {
            return;
        }
        self.request_confirm(ConfirmAction::DeleteLocalTracks(ids), window, cx);
    }

    pub fn request_delete_playlist(
        &mut self,
        id: PlaylistId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(playlist) = self.state.playlist(&id) else {
            return;
        };
        if !matches!(playlist.kind, PlaylistKind::User) {
            return;
        }
        self.request_confirm(ConfirmAction::DeletePlaylist(id), window, cx);
    }

    pub fn request_clear_online_cache(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.request_confirm(ConfirmAction::ClearOnlineCache, window, cx);
    }

    pub fn choose_online_cache_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let selected = match receiver.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                Ok(Ok(None)) => return,
                Ok(Err(_)) | Err(_) => {
                    let _ = this.update(cx, |app, cx| {
                        app.notify_key_kind(
                            MessageKey::ToastOnlineCachePickerFailed,
                            ToastKind::Error,
                            cx,
                        );
                    });
                    return;
                }
            };
            if let Some(path) = selected {
                let path = path.to_string_lossy().into_owned();
                let _ = this.update(cx, |app, cx| {
                    app.set_online_cache_dir(Some(path), cx);
                });
            }
        })
        .detach();
    }

    pub fn set_online_cache_dir(
        &mut self,
        path: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let normalized = path
            .map(|path| path.trim().to_owned())
            .filter(|path| !path.is_empty());
        if let Some(dir) = normalized.as_deref()
            && std::fs::create_dir_all(dir).is_err()
        {
            self.notify_key_kind(
                MessageKey::ToastOnlineCacheDirFailed,
                ToastKind::Error,
                cx,
            );
            return;
        }
        self.state.library.settings.online_cache_dir = normalized;
        self.refresh_online_cache_usage();
        self.notify_key_kind(
            MessageKey::ToastOnlineCacheDirChanged,
            ToastKind::Success,
            cx,
        );
    }

    fn clear_online_cache_now(&mut self, cx: &mut Context<Self>) {
        let cache_dir = self.online_cache_dir();
        let report = match storage::clear_online_cache(&cache_dir) {
            Ok(report) => report,
            Err(_) => {
                self.notify_key_kind(
                    MessageKey::ToastOnlineCacheClearFailed,
                    ToastKind::Error,
                    cx,
                );
                return;
            }
        };
        let removed_ids = self.state.purge_missing_cached_sources();
        if !removed_ids.is_empty() {
            let removed: HashSet<TrackId> = removed_ids.into_iter().collect();
            for id in &removed {
                self.missing_tracks.remove(id);
                self.local_covers.remove(id);
                self.online_covers.remove(id);
                self.online_audio_paths.remove(id);
                self.online_tracks.remove(id);
                self.online_pending_audio.remove(id);
                self.online_lyrics_loaded.remove(id);
                self.local_lyrics_loaded.remove(id);
                self.online_cover_loaded.remove(id);
            }
            self.state
                .library
                .online_sources
                .retain(|source| !removed.contains(&source.track_id));
            self.online_track_lookup
                .retain(|_, track_id| !removed.contains(track_id));
            self.selected_track_ids.retain(|id| !removed.contains(id));
            if self
                .selection_anchor
                .is_some_and(|id| removed.contains(&id))
            {
                self.selection_anchor = None;
            }
            if self
                .context_menu
                .as_ref()
                .is_some_and(|menu| removed.contains(&menu.track_id))
            {
                self.context_menu = None;
            }
            self.apply_playback_to_engine();
        }
        self.refresh_online_cache_usage();
        let freed = format_storage_size(self.locale, self.region(), report.freed_bytes);
        if report.failed_files > 0 {
            let failed = format_number(self.region(), report.failed_files);
            let message = trf(
                self.locale,
                MessageKey::ToastOnlineCacheClearPartial,
                &[("size", &freed), ("failed", &failed)],
            );
            self.notify_toast_kind(message, ToastKind::Error, cx);
        } else {
            let message = trf(
                self.locale,
                MessageKey::ToastOnlineCacheCleared,
                &[("size", &freed)],
            );
            self.notify_toast_kind(message, ToastKind::Success, cx);
        }
    }

    fn wait_for_engine_stop(&self) {
        let Some(engine) = &self.playback_engine else {
            return;
        };
        let deadline = Instant::now() + Duration::from_millis(800);
        while engine.snapshot().state != PlaybackState::Stopped && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn delete_local_tracks(&mut self, track_ids: &[TrackId], cx: &mut Context<Self>) {
        let mut cue_selected: Vec<(TrackId, String, u32)> = Vec::new();
        let mut normal_paths: Vec<PathBuf> = Vec::new();
        for id in track_ids {
            let Some(source) = self
                .state
                .library
                .local_sources
                .iter()
                .find(|source| source.track_id == *id)
            else {
                continue;
            };
            if self.is_cue_image_track(*id) {
                cue_selected.push((*id, source.path.clone(), source.start_ms));
            } else {
                let path = PathBuf::from(&source.path);
                if !normal_paths
                    .iter()
                    .any(|existing| paths_equal(existing, &path))
                {
                    normal_paths.push(path);
                }
            }
        }
        if cue_selected.is_empty() && normal_paths.is_empty() {
            return;
        }
        let was_playing = self.state.playback.is_playing;
        let mut removed_ids: Vec<TrackId> = Vec::new();
        for (id, path, start_ms) in &cue_selected {
            self.state.library.ignore_local_track(path, *start_ms);
            if self.state.remove_local_source(*id) {
                removed_ids.push(*id);
            }
        }

        let mut removed_paths: Vec<PathBuf> = Vec::new();
        let mut last_error: Option<std::io::Error> = None;
        if !normal_paths.is_empty() {
            let affected_ids: Vec<TrackId> = self
                .state
                .library
                .local_sources
                .iter()
                .filter(|source| {
                    normal_paths
                        .iter()
                        .any(|path| paths_equal(Path::new(&source.path), path))
                })
                .map(|source| source.track_id)
                .collect();
            let current_affected = self
                .state
                .playback
                .current_id()
                .is_some_and(|id| affected_ids.contains(&id));
            if current_affected {
                if let Some(engine) = &self.playback_engine {
                    engine.stop();
                }
                self.wait_for_engine_stop();
            }
            for path in &normal_paths {
                match std::fs::remove_file(path) {
                    Ok(()) => removed_paths.push(path.clone()),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        removed_paths.push(path.clone());
                    }
                    Err(error) => last_error = Some(error),
                }
            }
            if let Some(error) = &last_error {
                self.notify_toast_kind(
                    trf(
                        self.locale,
                        MessageKey::ToastLocalFileDeleteFailed,
                        &[("message", &error.to_string())],
                    ),
                    ToastKind::Error,
                    cx,
                );
            }
            if !removed_paths.is_empty() {
                let affected: Vec<TrackId> = self
                    .state
                    .library
                    .local_sources
                    .iter()
                    .filter(|source| {
                        removed_paths
                            .iter()
                            .any(|path| paths_equal(Path::new(&source.path), path))
                    })
                    .map(|source| source.track_id)
                    .collect();
                for id in affected {
                    if self.state.remove_local_source(id) {
                        removed_ids.push(id);
                    }
                }
            }
        }

        for id in removed_ids {
            self.missing_tracks.remove(&id);
            self.local_covers.remove(&id);
            self.online_covers.remove(&id);
            self.local_lyrics_loaded.remove(&id);
            self.selected_track_ids.retain(|selected| *selected != id);
            if self.selection_anchor == Some(id) {
                self.selection_anchor = None;
            }
            self.online_track_lookup.retain(|_, value| *value != id);
        }
        if was_playing && self.state.playback.current_id().is_some() {
            self.state.playback.is_playing = true;
            self.auto_skipped_tracks.clear();
            self.prepare_current_or_skip(cx);
        } else {
            self.apply_playback_to_engine();
        }
        let removed_cue = cue_selected
            .iter()
            .filter(|(id, _, _)| !self.state.library.is_local_source_track(*id))
            .count();
        if last_error.is_none() {
            if removed_paths.is_empty() && removed_cue > 0 {
                let count = format_number(self.region(), removed_cue as u64);
                let message = trf(
                    self.locale,
                    MessageKey::ToastCueRemovedFromLibrary,
                    &[("count", &count)],
                );
                self.notify_toast_kind(message, ToastKind::Success, cx);
            } else if removed_paths.len() > 1 {
                let count = format_number(self.region(), removed_paths.len() as u64);
                let message = trf(
                    self.locale,
                    MessageKey::ToastLocalFilesDeleted,
                    &[("count", &count)],
                );
                self.notify_toast_kind(message, ToastKind::Success, cx);
            } else if !removed_paths.is_empty() {
                self.notify_key_kind(MessageKey::ToastLocalFileDeleted, ToastKind::Success, cx);
            }
        }
    }

    fn delete_playlist_now(&mut self, id: &PlaylistId, cx: &mut Context<Self>) {
        let on_playlist_route = self.state.route == Route::Playlist
            && self.state.selected_playlist.as_ref() == Some(id);
        if !self.state.delete_playlist(id) {
            return;
        }
        if on_playlist_route {
            self.navigate_internal(Route::Playlists, cx);
        }
        self.notify_key_kind(MessageKey::ToastPlaylistDeleted, ToastKind::Success, cx);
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
                        app.notify_key_kind(
                            MessageKey::ToastScanPickerFailed,
                            ToastKind::Error,
                            cx,
                        );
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

    /// Replace the configured local roots with `roots` and scan them.
    ///
    /// Pending scans keep the previous library until they finish; a completed
    /// scan switches both the root set and the visible local tracks to this
    /// authoritative list. Use [`Self::rescan_local_library`] to rescan the
    /// current roots without changing them.
    pub fn start_local_scan(&mut self, roots: Vec<String>, cx: &mut Context<Self>) {
        let roots = normalized_roots(roots);
        if roots.is_empty() {
            return;
        }
        if self.scanning_local {
            self.notify_key(MessageKey::ToastScanStarted, cx);
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        if spawn_local_scan(
            roots,
            self.scan_tx.clone(),
            self.scan_progress_tx.clone(),
            cancel.clone(),
            true,
        ) {
            self.scanning_local = true;
            self.scan_cancelling = false;
            self.scan_progress = Some(ScanProgress::default());
            self.scan_cancel = Some(cancel);
            self.operations.begin(OperationKind::Scan);
            self.operations.set_processed(OperationKind::Scan, Some(0));
            self.notify_key(MessageKey::ToastScanStarted, cx);
        } else {
            self.notify_key_kind(MessageKey::ToastScanFailed, ToastKind::Error, cx);
        }
    }

    pub fn cancel_local_scan(&mut self, cx: &mut Context<Self>) {
        if !self.scanning_local || self.scan_cancelling {
            return;
        }
        let Some(cancel) = &self.scan_cancel else {
            return;
        };
        cancel.store(true, Ordering::Relaxed);
        self.scan_cancelling = true;
        self.notify_key(MessageKey::ToastScanCancelling, cx);
    }

    pub fn rescan_local_library(&mut self, cx: &mut Context<Self>) {
        if self.state.library.local_roots.is_empty() {
            return;
        }
        let roots = self.state.library.local_roots.clone();
        self.start_local_scan(roots, cx);
    }

    /// Refresh the missing-file status of local-source tracks against disk.
    pub fn refresh_missing_tracks(&mut self, cx: &mut Context<Self>) {
        let missing: HashSet<TrackId> = self
            .state
            .library
            .local_sources
            .iter()
            .filter(|source| !Path::new(&source.path).exists())
            .map(|source| source.track_id)
            .collect();
        if self.missing_tracks != missing {
            self.missing_tracks = missing;
            cx.notify();
        }
    }

    pub fn is_track_missing(&self, id: TrackId) -> bool {
        self.missing_tracks.contains(&id)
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
        self.create_open
            || self.add_to_playlist_for.is_some()
            || self.context_menu.is_some()
            || self.confirm_action.is_some()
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
            ModalFocusKey::CreateContainer
            | ModalFocusKey::AddContainer
            | ModalFocusKey::ConfirmContainer => cx.focus_handle().tab_stop(false),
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
        } else if self.confirm_action.is_some() {
            keys.push(ModalFocusKey::ConfirmCancel);
            keys.push(ModalFocusKey::ConfirmAccept);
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
        } else if self.add_to_playlist_for.is_some() {
            ModalFocusKey::AddContainer
        } else {
            ModalFocusKey::ConfirmContainer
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
        self.search_input
            .update(cx, |input, cx| input.focus_and_select_all(window, cx));
        cx.notify();
    }

    pub fn close_topmost_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.confirm_action.is_some() {
            self.cancel_pending_action(window, cx);
        } else if self.create_open {
            self.close_create_playlist(window, cx);
        } else if self.add_to_playlist_for.is_some() {
            self.close_add_to_playlist(window, cx);
        } else if self.context_menu.is_some() {
            self.close_track_context_menu(cx);
        } else if self.queue_open {
            self.close_queue(window, cx);
        } else if self.lyrics_open {
            self.close_lyrics(window, cx);
        } else if self.state.route == Route::Search {
            self.close_search(window, true, cx);
        }
    }

    pub fn submit_topmost_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.confirm_action.is_some() {
            self.confirm_pending_action(window, cx);
        } else if self.create_open {
            self.submit_create_playlist(window, cx);
        } else if self.add_to_playlist_for.is_some() {
            self.submit_add_playlist(window, cx);
        }
    }

    pub fn toggle_like(&mut self, id: TrackId, cx: &mut Context<Self>) {
        self.operations.begin(OperationKind::Favorite);
        let was_liked = self.state.library.track(id).map(|track| track.liked);
        self.state.toggle_like(id);
        self.operations.finish(OperationKind::Favorite);
        if was_liked == Some(false) {
            self.queue_online_cache_download(id, cx);
        }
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

    pub fn is_track_selected(&self, id: TrackId) -> bool {
        self.selected_track_ids.contains(&id)
    }

    pub fn select_only_track(&mut self, id: TrackId, cx: &mut Context<Self>) {
        if self.state.library.track(id).is_none() {
            return;
        }
        self.selected_track_ids.clear();
        self.selected_track_ids.push(id);
        self.selection_anchor = Some(id);
        cx.notify();
    }

    pub fn toggle_track_selection(&mut self, id: TrackId, cx: &mut Context<Self>) {
        if self.state.library.track(id).is_none() {
            return;
        }
        if let Some(index) = self
            .selected_track_ids
            .iter()
            .position(|track_id| *track_id == id)
        {
            self.selected_track_ids.remove(index);
        } else {
            self.selected_track_ids.push(id);
        }
        self.selection_anchor = Some(id);
        cx.notify();
    }

    /// Extend the selection from the anchor to `target` using the visible row
    /// order of the table that was clicked.
    pub fn select_track_range(
        &mut self,
        ordered: &[TrackId],
        target: TrackId,
        cx: &mut Context<Self>,
    ) {
        let Some(target_index) = ordered.iter().position(|id| *id == target) else {
            return;
        };
        let anchor = self
            .selection_anchor
            .filter(|id| self.state.library.track(*id).is_some())
            .unwrap_or(target);
        let anchor_index = ordered
            .iter()
            .position(|id| *id == anchor)
            .unwrap_or(target_index);
        let (start, end) = if anchor_index <= target_index {
            (anchor_index, target_index)
        } else {
            (target_index, anchor_index)
        };
        for id in &ordered[start..=end] {
            if self.state.library.track(*id).is_some()
                && !self.selected_track_ids.contains(id)
            {
                self.selected_track_ids.push(*id);
            }
        }
        self.selection_anchor = Some(anchor);
        cx.notify();
    }

    pub fn clear_track_selection(&mut self, cx: &mut Context<Self>) {
        if self.selected_track_ids.is_empty() && self.selection_anchor.is_none() {
            return;
        }
        self.selected_track_ids.clear();
        self.selection_anchor = None;
        cx.notify();
    }

    fn selected_existing_ids(&self) -> Vec<TrackId> {
        self.selected_track_ids
            .iter()
            .copied()
            .filter(|id| self.state.library.track(*id).is_some())
            .collect()
    }

    pub fn batch_play_selected(&mut self, cx: &mut Context<Self>) {
        let ids = self.selected_existing_ids();
        if ids.is_empty() {
            return;
        }
        self.state.play_track_list(ids, 0);
        self.auto_skipped_tracks.clear();
        self.prepare_current_or_skip(cx);
        cx.notify();
    }

    pub fn batch_toggle_like_selected(&mut self, cx: &mut Context<Self>) {
        let ids = self.selected_existing_ids();
        if ids.is_empty() {
            return;
        }
        self.operations.begin(OperationKind::Favorite);
        let all_liked = ids
            .iter()
            .filter_map(|id| self.state.library.track(*id))
            .all(|track| track.liked);
        let target_liked = !all_liked;
        let mut changed = false;
        let mut newly_liked = Vec::new();
        for id in ids {
            if let Some(track) = self.state.library.track(id) {
                if track.liked != target_liked {
                    self.state.toggle_like(id);
                    changed = true;
                    if target_liked {
                        newly_liked.push(id);
                    }
                }
            }
        }
        self.operations.finish(OperationKind::Favorite);
        for id in newly_liked {
            self.queue_online_cache_download(id, cx);
        }
        if changed {
            let key = if target_liked {
                MessageKey::ToastLiked
            } else {
                MessageKey::ToastUnliked
            };
            let text = tr(self.locale, key).to_owned();
            self.notify_toast(text, cx);
        } else {
            cx.notify();
        }
    }

    pub fn open_add_to_playlist_for_selection(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ids = self.selected_existing_ids();
        let Some(first) = ids.first().copied() else {
            return;
        };
        if ids.len() == 1 {
            self.open_add_to_playlist(first, window, cx);
            return;
        }
        self.remember_modal_return_focus(window, cx);
        self.invalidate_queue_focus_restore();
        self.add_to_playlist_for = Some(first);
        self.add_to_playlist_targets = ids;
        self.create_open = false;
        self.queue_open = false;
        self.context_menu = None;
        self.add_playlist_error = None;
        self.add_playlist_name_input.update(cx, |input, cx| {
            input.clear(window, cx);
            input.focus(window, cx);
        });
        self.sync_input_error_descriptions(cx);
        cx.notify();
    }

    pub fn remove_selected_from_playlist(
        &mut self,
        playlist_id: PlaylistId,
        cx: &mut Context<Self>,
    ) {
        let ids = self.selected_existing_ids();
        if ids.is_empty() {
            return;
        }
        self.operations.begin(OperationKind::Playlist);
        let removed = self
            .state
            .remove_tracks_from_playlist(&playlist_id, &ids);
        self.operations.finish(OperationKind::Playlist);
        self.selected_track_ids.clear();
        self.selection_anchor = None;
        self.context_menu = None;
        if removed > 0 {
            let count = removed.to_string();
            let message = trf(
                self.locale,
                MessageKey::ToastRemovedTracks,
                &[("count", &count)],
            );
            self.notify_toast(message, cx);
        } else {
            cx.notify();
        }
    }

    pub fn move_playlist_track(
        &mut self,
        playlist_id: PlaylistId,
        from: usize,
        to: usize,
        cx: &mut Context<Self>,
    ) {
        let visible_raw_indices = {
            let Some(playlist) = self.state.playlist(&playlist_id) else {
                return;
            };
            playlist
                .track_ids
                .iter()
                .enumerate()
                .filter(|(_, track_id)| {
                    self.state.library.is_track_visible(**track_id)
                        && self.state.library.track(**track_id).is_some()
                })
                .map(|(raw_index, _)| raw_index)
                .collect::<Vec<_>>()
        };
        let (Some(&raw_from), Some(&raw_to)) = (
            visible_raw_indices.get(from),
            visible_raw_indices.get(to),
        ) else {
            return;
        };
        if self
            .state
            .move_track_in_playlist(&playlist_id, raw_from, raw_to)
        {
            cx.notify();
        }
    }

    pub fn open_track_context_menu(
        &mut self,
        track_id: TrackId,
        playlist_id: Option<PlaylistId>,
        position: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        if self.state.library.track(track_id).is_none() {
            return;
        }
        if !self.selected_track_ids.contains(&track_id) {
            self.selected_track_ids.clear();
            self.selected_track_ids.push(track_id);
            self.selection_anchor = Some(track_id);
        }
        self.context_menu = Some(TrackContextMenu {
            track_id,
            playlist_id,
            position,
        });
        cx.notify();
    }

    pub fn close_track_context_menu(&mut self, cx: &mut Context<Self>) {
        if self.context_menu.is_some() {
            self.context_menu = None;
            cx.notify();
        }
    }

    pub fn toggle_reduce_motion(&mut self, cx: &mut Context<Self>) {
        let settings = &mut self.state.library.settings;
        settings.reduce_motion = !settings.reduce_motion;
        cx.set_reduce_motion(settings.reduce_motion);
        cx.notify();
    }

    pub fn set_crossfade_ms(&mut self, milliseconds: u16, cx: &mut Context<Self>) {
        let milliseconds = milliseconds.min(10_000);
        self.state.library.settings.crossfade_ms = milliseconds;
        if let Some(engine) = &self.playback_engine {
            engine.set_crossfade_ms(u32::from(milliseconds));
        }
        cx.notify();
    }

    pub fn providers(&self) -> &ProviderRegistry {
        &self.providers
    }

    pub fn provider_enabled(&self, provider_id: &str) -> bool {
        self.state
            .library
            .settings
            .provider_preferences
            .get(provider_id)
            .copied()
            .unwrap_or_else(|| {
                self.providers
                    .providers()
                    .iter()
                    .any(|provider| provider.id() == provider_id)
            })
    }

    pub fn toggle_provider_enabled(&mut self, provider_id: &str, cx: &mut Context<Self>) {
        let Some(name) = self
            .providers
            .providers()
            .iter()
            .find(|provider| provider.id() == provider_id)
            .map(|provider| provider.display_name().to_owned())
        else {
            return;
        };
        let enabled = !self.provider_enabled(provider_id);
        self.state
            .library
            .settings
            .provider_preferences
            .insert(provider_id.to_owned(), enabled);
        self.schedule_online_search();
        let key = if enabled {
            MessageKey::ToastProviderEnabled
        } else {
            MessageKey::ToastProviderDisabled
        };
        let message = trf(self.locale, key, &[("name", &name)]);
        let kind = if enabled {
            ToastKind::Success
        } else {
            ToastKind::Info
        };
        self.notify_toast_kind(message, kind, cx);
    }

    pub fn toggle_online_services(&mut self, cx: &mut Context<Self>) {
        let enabled = !self.has_enabled_online_provider();
        let provider_ids: Vec<String> = self
            .providers
            .providers()
            .iter()
            .filter(|provider| provider.capabilities().search_tracks)
            .map(|provider| provider.id().to_owned())
            .collect();
        if provider_ids.is_empty() {
            return;
        }
        for provider_id in provider_ids {
            self.state
                .library
                .settings
                .provider_preferences
                .insert(provider_id, enabled);
        }
        self.schedule_online_search();
        let key = if enabled {
            MessageKey::ToastOnlineServicesEnabled
        } else {
            MessageKey::ToastOnlineServicesDisabled
        };
        let kind = if enabled {
            ToastKind::Success
        } else {
            ToastKind::Info
        };
        self.notify_key_kind(key, kind, cx);
    }

    fn reset_online_search(&mut self) {
        if let Some(cancel) = self.online_search_cancel.take() {
            cancel.cancel();
        }
        self.cleanup_search_online_tracks();
        self.reset_selection_for_navigation();
        self.operations.finish(OperationKind::OnlineSearch);
        self.online_search_pending_ms = None;
        self.online_search_seq = self.online_search_seq.wrapping_add(1);
        self.online_results.clear();
        self.online_next_offset = None;
        self.online_loading_more = false;
        self.online_status = OnlineSearchStatus::Idle;
    }

    fn schedule_online_search(&mut self) {
        if let Some(cancel) = self.online_search_cancel.take() {
            cancel.cancel();
        }
        self.cleanup_search_online_tracks();
        self.reset_selection_for_navigation();
        self.operations.finish(OperationKind::OnlineSearch);
        let query = self.query.trim().to_owned();
        self.online_results.clear();
        self.online_next_offset = None;
        self.online_loading_more = false;
        if query.is_empty() || !self.has_enabled_online_provider() {
            self.online_search_pending_ms = None;
            self.online_search_seq = self.online_search_seq.wrapping_add(1);
            self.online_status = OnlineSearchStatus::Idle;
            return;
        }
        self.online_search_pending_ms = Some(ONLINE_SEARCH_DEBOUNCE_MS);
        self.online_status = OnlineSearchStatus::Loading;
    }

    fn tick_online_search(&mut self, delta_ms: u32) {
        if let Some(pending) = self.online_search_pending_ms {
            let remaining =
                pending.saturating_sub(delta_ms.min(u32::from(u16::MAX)) as u16);
            if remaining == 0 {
                self.online_search_pending_ms = None;
                self.start_online_search();
            } else {
                self.online_search_pending_ms = Some(remaining);
            }
        }
    }

    fn start_online_search(&mut self) {
        let query = self.query.trim().to_owned();
        if query.is_empty() {
            self.operations.finish(OperationKind::OnlineSearch);
            return;
        }
        let Some(provider) = self
            .providers
            .providers()
            .iter()
            .find(|provider| {
                provider.capabilities().search_tracks && self.provider_enabled(provider.id())
            })
            .cloned()
        else {
            self.operations.finish(OperationKind::OnlineSearch);
            self.online_status = OnlineSearchStatus::Idle;
            return;
        };
        if let Some(cancel) = self.online_search_cancel.take() {
            cancel.cancel();
        }
        self.operations.finish(OperationKind::OnlineSearch);
        self.operations.begin(OperationKind::OnlineSearch);
        let cancel = CancellationToken::new();
        self.online_search_cancel = Some(cancel.clone());
        self.online_search_seq = self.online_search_seq.wrapping_add(1);
        let seq = self.online_search_seq;
        let provider_id = provider.id().to_owned();
        let tx = self.online_search_tx.clone();
        self.online_status = OnlineSearchStatus::Loading;
        self.online_next_offset = None;
        self.online_loading_more = false;
        let spawn_result = std::thread::Builder::new()
            .name("x-music-online-search".into())
            .spawn(move || {
                let request = ProviderSearchRequest::new(query.clone(), ONLINE_SEARCH_LIMIT)
                    .with_cancel(cancel);
                let result = provider.search(&request);
                let _ = tx.send(OnlineSearchOutcome {
                    seq,
                    query,
                    provider_id,
                    offset: 0,
                    result,
                });
            });
        if spawn_result.is_err() {
            self.operations.finish(OperationKind::OnlineSearch);
            self.online_search_cancel = None;
            self.online_status = OnlineSearchStatus::Failed(
                provider_error_message(self.locale, ProviderErrorCode::Unavailable),
            );
        }
    }

    fn poll_online_search(&mut self) -> bool {
        let mut changed = false;
        while let Ok(outcome) = self.online_search_rx.try_recv() {
            if outcome.seq != self.online_search_seq
                || outcome.query != self.query.trim()
            {
                continue;
            }
            changed = true;
            self.operations.finish(OperationKind::OnlineSearch);
            self.online_search_cancel = None;
            match outcome.result {
                Ok(page) => {
                    let next_offset = page.next_offset;
                    let items = page.tracks.into_iter().map(|track| OnlineSearchItem {
                        provider_id: outcome.provider_id.clone(),
                        track,
                    });
                    if outcome.offset == 0 {
                        self.online_results = items.collect();
                        self.materialize_online_search_tracks(0);
                    } else {
                        let mut seen: HashSet<(String, String)> = self
                            .online_results
                            .iter()
                            .map(|item| {
                                (
                                    item.track.title.trim().to_lowercase(),
                                    item.track.artist.trim().to_lowercase(),
                                )
                            })
                            .collect();
                        let start_index = self.online_results.len();
                        for item in items {
                            let key = (
                                item.track.title.trim().to_lowercase(),
                                item.track.artist.trim().to_lowercase(),
                            );
                            if seen.insert(key) {
                                self.online_results.push(item);
                            }
                        }
                        self.materialize_online_search_tracks(start_index);
                    }
                    self.online_next_offset = next_offset;
                    self.online_loading_more = false;
                    self.online_status = OnlineSearchStatus::Loaded;
                }
                Err(error) if error.code == ProviderErrorCode::Cancelled => {
                    self.online_loading_more = false;
                }
                Err(error) => {
                    self.online_loading_more = false;
                    if outcome.offset == 0 {
                        self.online_results.clear();
                        self.online_next_offset = None;
                        self.online_status = OnlineSearchStatus::Failed(
                            provider_error_message(self.locale, error.code),
                        );
                    }
                }
            }
        }
        changed
    }

    pub fn load_more_online_results(&mut self, cx: &mut Context<Self>) {
        if self.online_loading_more {
            return;
        }
        let Some(offset) = self.online_next_offset else {
            return;
        };
        let query = self.query.trim().to_owned();
        if query.is_empty() {
            return;
        }
        let Some(provider) = self
            .providers
            .providers()
            .iter()
            .find(|provider| {
                provider.capabilities().search_tracks && self.provider_enabled(provider.id())
            })
            .cloned()
        else {
            return;
        };
        if let Some(cancel) = self.online_search_cancel.take() {
            cancel.cancel();
        }
        self.operations.finish(OperationKind::OnlineSearch);
        self.operations.begin(OperationKind::OnlineSearch);
        let cancel = CancellationToken::new();
        self.online_search_cancel = Some(cancel.clone());
        self.online_search_seq = self.online_search_seq.wrapping_add(1);
        let seq = self.online_search_seq;
        let provider_id = provider.id().to_owned();
        let tx = self.online_search_tx.clone();
        self.online_loading_more = true;
        let spawn_result = std::thread::Builder::new()
            .name("x-music-online-search-more".into())
            .spawn(move || {
                let request = ProviderSearchRequest::new(query.clone(), ONLINE_SEARCH_LIMIT)
                    .with_offset(offset)
                    .with_cancel(cancel);
                let result = provider.search(&request);
                let _ = tx.send(OnlineSearchOutcome {
                    seq,
                    query,
                    provider_id,
                    offset,
                    result,
                });
            });
        if spawn_result.is_err() {
            self.operations.finish(OperationKind::OnlineSearch);
            self.online_search_cancel = None;
            self.online_loading_more = false;
        }
        cx.notify();
    }

    pub fn retry_online_search(&mut self, cx: &mut Context<Self>) {
        self.start_online_search();
        cx.notify();
    }

    fn materialize_online_search_tracks(&mut self, start: usize) {
        let items: Vec<OnlineSearchItem> = self.online_results.iter().skip(start).cloned().collect();
        for item in &items {
            let key = (item.provider_id.clone(), item.track.id.clone());
            let existed = self
                .online_track_lookup
                .get(&key)
                .is_some_and(|id| self.state.library.track(*id).is_some());
            let track_id = self.ensure_online_search_item_track(item);
            if !existed {
                self.search_materialized_online_ids.insert(track_id);
            }
        }
    }

    fn cleanup_search_online_tracks(&mut self) {
        if self.search_materialized_online_ids.is_empty() {
            return;
        }
        let referenced: HashSet<TrackId> = self
            .state
            .library
            .playlists
            .iter()
            .flat_map(|playlist| playlist.track_ids.iter().copied())
            .chain(self.state.library.recent_ids.iter().copied())
            .chain(self.state.playback.queue.iter().copied())
            .collect();
        let pending_targets: HashSet<TrackId> = self
            .add_to_playlist_targets
            .iter()
            .copied()
            .chain(self.add_to_playlist_for)
            .collect();
        let current = self.state.playback.current_id();
        let ids = std::mem::take(&mut self.search_materialized_online_ids);
        for id in ids {
            let keep = referenced.contains(&id)
                || pending_targets.contains(&id)
                || current == Some(id)
                || self
                    .state
                    .library
                    .track(id)
                    .is_some_and(|track| track.liked)
                || self.state.library.is_local_source_track(id);
            if keep {
                self.search_materialized_online_ids.insert(id);
                continue;
            }
            self.state.library.tracks.retain(|track| track.id != id);
            self.state
                .library
                .online_sources
                .retain(|source| source.track_id != id);
            self.online_tracks.remove(&id);
            self.online_track_lookup.retain(|_, track_id| *track_id != id);
            self.local_covers.remove(&id);
            self.online_covers.remove(&id);
            self.online_lyrics_loaded.remove(&id);
            self.local_lyrics_loaded.remove(&id);
            self.online_cover_loaded.remove(&id);
        }
        self.selected_track_ids
            .retain(|id| self.state.library.track(*id).is_some());
        if self
            .selection_anchor
            .is_some_and(|id| self.state.library.track(id).is_none())
        {
            self.selection_anchor = None;
        }
        if self
            .context_menu
            .as_ref()
            .is_some_and(|menu| self.state.library.track(menu.track_id).is_none())
        {
            self.context_menu = None;
        }
    }

    fn sync_search_online_tracks_for_route(&mut self) {
        if self.state.route == Route::Search {
            if !self.online_results.is_empty() {
                self.materialize_online_search_tracks(0);
            }
        } else {
            self.cleanup_search_online_tracks();
        }
    }

    fn maybe_auto_load_more_online_results(&mut self, cx: &mut Context<Self>) {
        if self.state.route != Route::Search
            || self.search_source != SearchSource::Online
            || self.query.trim().is_empty()
            || self.online_loading_more
            || self.online_status != OnlineSearchStatus::Loaded
            || self.online_next_offset.is_none()
        {
            return;
        }
        let max_scroll = self.content_scroll.max_offset().y;
        let offset = self.content_scroll.offset().y;
        if max_scroll + offset <= px(240.0) {
            self.load_more_online_results(cx);
        }
    }

    pub fn play_online_result(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(item) = self.online_results.get(index).cloned() else {
            return;
        };
        let key = (item.provider_id.clone(), item.track.id.clone());
        if let Some(cached_source) = self
            .state
            .library
            .cached_online_source(&item.provider_id, &item.track.id)
            .cloned()
        {
            if cached_audio_ready(Path::new(&cached_source.path)) {
                self.online_track_lookup.insert(key, cached_source.track_id);
                if self.state.playback.current_id() == Some(cached_source.track_id) {
                    self.toggle_playback(cx);
                } else {
                    self.play_track(cached_source.track_id, cx);
                }
                return;
            }
            // The cached file was removed or truncated. Reuse the same track
            // id and fall back to a fresh download into the stable cache path.
            self.state
                .library
                .local_sources
                .retain(|source| source.track_id != cached_source.track_id);
            if let Some(track) = self
                .state
                .library
                .tracks
                .iter_mut()
                .find(|track| track.id == cached_source.track_id)
            {
                track.local = false;
            }
            self.local_covers.remove(&cached_source.track_id);
            self.online_covers.remove(&cached_source.track_id);
            self.online_tracks.insert(
                cached_source.track_id,
                OnlineTrackMeta {
                    provider_id: item.provider_id.clone(),
                    remote_id: item.track.id.clone(),
                    info: ProviderTrackInfo::from(&item.track),
                },
            );
            self.online_track_lookup.insert(key, cached_source.track_id);
            self.remember_online_source(cached_source.track_id, &item.provider_id, &item.track.id);
            if self.state.playback.current_id() == Some(cached_source.track_id) {
                self.toggle_playback(cx);
            } else {
                self.play_track(cached_source.track_id, cx);
            }
            return;
        }
        let track_id = self.ensure_online_search_item_track(&item);
        if self.state.playback.current_id() == Some(track_id) {
            self.toggle_playback(cx);
        } else {
            self.play_track(track_id, cx);
        }
    }

    pub fn open_add_to_playlist_for_online_result(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.online_results.get(index).cloned() else {
            return;
        };
        let track_id = self.ensure_online_search_item_track(&item);
        self.open_add_to_playlist(track_id, window, cx);
    }

    fn remember_online_source(
        &mut self,
        track_id: TrackId,
        provider_id: &str,
        remote_id: &str,
    ) {
        if let Some(existing) = self
            .state
            .library
            .online_sources
            .iter_mut()
            .find(|source| source.track_id == track_id)
        {
            existing.provider_id = provider_id.to_owned();
            existing.remote_id = remote_id.to_owned();
        } else {
            self.state.library.online_sources.push(OnlineSource {
                track_id,
                provider_id: provider_id.to_owned(),
                remote_id: remote_id.to_owned(),
            });
        }
    }

    fn start_orphan_online_recovery(&mut self, track_id: TrackId) {
        if self.recovering_online_tracks.contains(&track_id)
            || self.online_tracks.contains_key(&track_id)
        {
            return;
        }
        let Some(track) = self.state.library.track(track_id).cloned() else {
            return;
        };
        if track.local || self.state.library.is_local_source_track(track_id) {
            return;
        }
        let Some(provider) = self
            .providers
            .providers()
            .iter()
            .find(|provider| {
                provider.capabilities().search_tracks && self.provider_enabled(provider.id())
            })
            .cloned()
        else {
            return;
        };
        let query = format!("{} {}", track.title.trim(), track.artist.trim());
        if query.trim().is_empty() {
            return;
        }
        self.recovering_online_tracks.insert(track_id);
        let provider_id = provider.id().to_owned();
        let tx = self.online_job_tx.clone();
        let spawned = std::thread::Builder::new()
            .name("x-music-online-recover".into())
            .spawn(move || {
                let request = ProviderSearchRequest::new(query, 8);
                let result = provider.search(&request).and_then(|page| {
                    select_best_lyric_candidate(
                        &track.title,
                        &track.artist,
                        &track.album,
                        track.duration_ms,
                        &page.tracks,
                    )
                    .cloned()
                    .ok_or_else(|| ProviderError::not_found("no matching online track"))
                });
                let _ = tx.send(OnlineJobOutcome::RecoveredOnlineTrack {
                    track_id,
                    provider_id,
                    result,
                });
            });
        if spawned.is_err() {
            self.recovering_online_tracks.remove(&track_id);
        }
    }

    fn recover_orphan_online_tracks(&mut self) {
        let orphan_ids: Vec<TrackId> = self
            .state
            .library
            .visible_tracks()
            .into_iter()
            .filter(|track| {
                !track.local
                    && !self.online_tracks.contains_key(&track.id)
                    && !self.state.library.is_local_source_track(track.id)
                    && !self.recovering_online_tracks.contains(&track.id)
            })
            .map(|track| track.id)
            .take(16)
            .collect();
        for track_id in orphan_ids {
            self.start_orphan_online_recovery(track_id);
        }
    }

    pub fn remove_tracks_from_library(
        &mut self,
        ids: Vec<TrackId>,
        cx: &mut Context<Self>,
    ) {
        let existing: Vec<TrackId> = ids
            .into_iter()
            .filter(|id| self.state.library.track(*id).is_some())
            .collect();
        if existing.is_empty() {
            return;
        }
        let current_affected = self
            .state
            .playback
            .current_id()
            .is_some_and(|id| existing.contains(&id));
        if current_affected {
            if let Some(engine) = &self.playback_engine {
                engine.stop();
            }
            self.wait_for_engine_stop();
        }
        let was_playing = self.state.playback.is_playing;
        let removed = self.state.remove_library_tracks(&existing);
        if removed.is_empty() {
            return;
        }
        let removed_set: HashSet<TrackId> = removed.iter().copied().collect();
        self.online_background_queue
            .retain(|id| !removed_set.contains(id));
        for id in &removed {
            self.missing_tracks.remove(id);
            self.local_covers.remove(id);
            self.online_covers.remove(id);
            self.online_audio_paths.remove(id);
            self.online_streams.remove(id);
            self.online_pending_audio.remove(id);
            self.online_tracks.remove(id);
            self.recovering_online_tracks.remove(id);
            self.online_lyrics_loaded.remove(id);
            self.local_lyrics_loaded.remove(id);
            self.online_cover_loaded.remove(id);
            self.state
                .library
                .online_sources
                .retain(|source| source.track_id != *id);
        }
        self.online_track_lookup
            .retain(|_, track_id| !removed_set.contains(track_id));
        self.selected_track_ids
            .retain(|id| !removed_set.contains(id));
        if self
            .selection_anchor
            .is_some_and(|id| removed_set.contains(&id))
        {
            self.selection_anchor = None;
        }
        self.context_menu = None;
        if was_playing && self.state.playback.current_id().is_some() {
            self.state.playback.is_playing = true;
            self.auto_skipped_tracks.clear();
            self.prepare_current_or_skip(cx);
        } else {
            self.apply_playback_to_engine();
        }
        let count = format_number(self.region(), removed.len() as u64);
        let message = trf(
            self.locale,
            MessageKey::ToastRemovedFromLibrary,
            &[("count", count.as_str())],
        );
        self.notify_toast_kind(message, ToastKind::Success, cx);
        cx.notify();
    }

    fn ensure_online_search_item_track(&mut self, item: &OnlineSearchItem) -> TrackId {
        let key = (item.provider_id.clone(), item.track.id.clone());
        if let Some(track_id) = self.online_track_lookup.get(&key).copied()
            && self.state.library.track(track_id).is_some()
        {
            if !self.state.library.is_local_source_track(track_id) {
                self.online_tracks
                    .entry(track_id)
                    .or_insert_with(|| OnlineTrackMeta {
                        provider_id: item.provider_id.clone(),
                        remote_id: item.track.id.clone(),
                        info: ProviderTrackInfo::from(&item.track),
                    });
                self.remember_online_source(track_id, &item.provider_id, &item.track.id);
            }
            return track_id;
        }
        let track_id = self.allocate_online_track_id(&item.provider_id, &item.track.id);
        let duration_ms = u32::try_from(item.track.duration_ms).unwrap_or(u32::MAX);
        self.state.library.tracks.push(Track {
            id: track_id,
            title: item.track.title.clone(),
            artist: item.track.artist.clone(),
            album: item.track.album.clone(),
            duration_ms,
            source_start_ms: 0,
            format: AudioFormat::Mp3,
            bit_depth: None,
            sample_rate_khz: None,
            year: 0,
            genre: String::new(),
            cover: cover_for_path(&format!(
                "online:{}:{}",
                item.provider_id, item.track.id
            )),
            liked: false,
            local: false,
            added_days_ago: 0,
            lyrics: Vec::new(),
        });
        self.online_tracks.insert(
            track_id,
            OnlineTrackMeta {
                provider_id: item.provider_id.clone(),
                remote_id: item.track.id.clone(),
                info: ProviderTrackInfo::from(&item.track),
            },
        );
        self.online_track_lookup.insert(key, track_id);
        self.remember_online_source(track_id, &item.provider_id, &item.track.id);
        track_id
    }

    fn allocate_online_track_id(&self, provider_id: &str, remote_id: &str) -> TrackId {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in format!("online:{provider_id}:{remote_id}").bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x1000_0000_01b3);
        }
        let mut candidate = TrackId((hash as u32).max(1));
        while self
            .state
            .library
            .tracks
            .iter()
            .any(|track| track.id == candidate)
        {
            candidate = TrackId(candidate.0.wrapping_add(1).max(1));
        }
        candidate
    }

    pub fn cycle_repeat(&mut self, cx: &mut Context<Self>) {
        self.state.cycle_playback_mode();
        cx.notify();
    }

    pub fn toggle_shuffle(&mut self, cx: &mut Context<Self>) {
        let enabled = !self.state.playback.shuffle;
        self.state.set_shuffle(enabled);
        cx.notify();
    }

    pub fn set_lyrics_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.lyrics_open = open;
        if open {
            self.queue_open = false;
            self.invalidate_queue_focus_restore();
            self.lyrics_last_track = None;
            if let Some(id) = self.state.playback.current_id() {
                self.ensure_local_lyrics(id, cx);
            }
        }
        cx.notify();
    }

    /// Close the now-playing view from a pointer or keyboard dismissal. Return
    /// focus to the dock's lyrics toggle on the next frame instead of leaving
    /// it on a page element that is no longer rendered.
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
        self.lyrics_last_track = None;
        cx.notify();
    }

    pub fn set_lyrics_follow(&mut self, follow: bool, cx: &mut Context<Self>) {
        self.lyrics_follow = follow;
        if follow {
            self.lyrics_last_track = None;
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
        components::background::preload(id);
        self.theme = Theme::from_id(id);
        self.state.library.settings.theme = id;
        self.sync_text_inputs(cx);
        cx.notify();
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
        self.add_to_playlist_targets.clear();
        self.context_menu = None;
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

        self.operations.begin(OperationKind::Playlist);
        let selected_tracks = self.selected_create_tracks.clone();
        let playlist_id = self.state.create_playlist(
            trimmed_name,
            trimmed_description,
            selected_tracks.clone(),
        );
        self.state.open_playlist(playlist_id);
        self.operations.finish(OperationKind::Playlist);
        for track_id in selected_tracks {
            self.queue_online_cache_download(track_id, cx);
        }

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
        self.add_to_playlist_targets = vec![track_id];
        self.create_open = false;
        self.queue_open = false;
        self.context_menu = None;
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
        self.add_to_playlist_targets.clear();
        self.add_playlist_error = None;
        self.sync_input_error_descriptions(cx);
        self.restore_modal_focus(window, cx);
    }

    pub(crate) fn add_to_playlist_target_ids(&self) -> Vec<TrackId> {
        if !self.add_to_playlist_targets.is_empty() {
            return self
                .add_to_playlist_targets
                .iter()
                .copied()
                .filter(|id| self.state.library.track(*id).is_some())
                .collect();
        }
        self.add_to_playlist_for
            .filter(|id| self.state.library.track(*id).is_some())
            .into_iter()
            .collect()
    }

    pub fn add_track_to_playlist(
        &mut self,
        playlist_id: PlaylistId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let targets = self.add_to_playlist_target_ids();
        if targets.is_empty() {
            return;
        }
        let Some(playlist_name) = self
            .state
            .playlist(&playlist_id)
            .map(|playlist| playlist.name.clone())
        else {
            return;
        };
        let total = targets.len();
        let mut added = 0usize;
        self.operations.begin(OperationKind::Playlist);
        for &track_id in &targets {
            if self.state.add_track_to_playlist(&playlist_id, track_id) {
                added += 1;
            }
        }
        self.operations.finish(OperationKind::Playlist);
        for track_id in targets {
            self.queue_online_cache_download(track_id, cx);
        }
        self.add_to_playlist_for = None;
        self.add_to_playlist_targets.clear();
        self.add_playlist_error = None;
        self.sync_input_error_descriptions(cx);
        self.restore_modal_focus(window, cx);
        let message = if total > 1 {
            if added > 0 {
                let count = added.to_string();
                trf(
                    self.locale,
                    MessageKey::ToastAddedTracksToPlaylist,
                    &[("name", &playlist_name), ("count", &count)],
                )
            } else {
                trf(
                    self.locale,
                    MessageKey::ToastAlreadyInPlaylist,
                    &[("name", &playlist_name)],
                )
            }
        } else {
            let key = if added > 0 {
                MessageKey::ToastAddedToPlaylist
            } else {
                MessageKey::ToastAlreadyInPlaylist
            };
            trf(self.locale, key, &[("name", &playlist_name)])
        };
        self.notify_toast(message, cx);
    }

    /// Create a playlist from the inline picker input and include the target
    /// track immediately, keeping the current route unchanged.
    pub fn submit_add_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let targets = self.add_to_playlist_target_ids();
        if targets.is_empty() {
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

        let track_count = targets.len();
        self.operations.begin(OperationKind::Playlist);
        self.state
            .create_playlist(trimmed_name, "", targets.clone());
        self.operations.finish(OperationKind::Playlist);
        for track_id in targets {
            self.queue_online_cache_download(track_id, cx);
        }
        self.add_playlist_name_input.update(cx, |input, cx| {
            input.clear(window, cx);
        });
        self.add_to_playlist_for = None;
        self.add_to_playlist_targets.clear();
        self.add_playlist_error = None;
        self.sync_input_error_descriptions(cx);
        self.restore_modal_focus(window, cx);

        let toast = if track_count > 1 {
            let count = track_count.to_string();
            trf(
                self.locale,
                MessageKey::ToastPlaylistCreatedWithTracks,
                &[("name", trimmed_name), ("count", &count)],
            )
        } else {
            trf(
                self.locale,
                MessageKey::ToastPlaylistCreatedWithTrack,
                &[("name", trimmed_name)],
            )
        };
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
            if should_restore_queue_focus(
                app.queue_open,
                app.modal_open(),
                handle.is_rendered(window),
            ) {
                window.focus(&handle, cx);
            }
        });
    }

    pub fn open_queue(&mut self, cx: &mut Context<Self>) {
        self.invalidate_queue_focus_restore();
        self.queue_open = true;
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

    pub fn set_search_source(&mut self, source: SearchSource, cx: &mut Context<Self>) {
        if self.search_source != source {
            self.search_source = source;
            self.reset_selection_for_navigation();
            cx.notify();
        }
    }

    pub fn set_settings_section(&mut self, section: SettingsSection, cx: &mut Context<Self>) {
        if self.settings_section != section {
            self.settings_section = section;
            self.content_scroll
                .set_offset(point(px(0.0), px(0.0)));
            cx.notify();
        }
    }

    pub fn set_library_browse(&mut self, browse: LibraryBrowse, cx: &mut Context<Self>) {
        if self.library_browse != browse {
            self.library_browse = browse;
            self.library_artist_key = None;
            self.library_album_key = None;
            self.content_scroll
                .set_offset(point(px(0.0), px(0.0)));
            cx.notify();
        }
    }

    pub fn open_library_artist(&mut self, key: String, cx: &mut Context<Self>) {
        self.library_browse = LibraryBrowse::Artists;
        self.library_artist_key = Some(key);
        self.library_album_key = None;
        self.content_scroll
            .set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }

    pub fn open_library_album(&mut self, key: String, cx: &mut Context<Self>) {
        self.library_browse = LibraryBrowse::Albums;
        self.library_album_key = Some(key);
        self.library_artist_key = None;
        self.content_scroll
            .set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }

    pub fn clear_library_detail(&mut self, cx: &mut Context<Self>) {
        if self.library_artist_key.is_none() && self.library_album_key.is_none() {
            return;
        }
        self.library_artist_key = None;
        self.library_album_key = None;
        self.content_scroll
            .set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }

    pub fn notify_toast(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.notify_toast_kind(text, ToastKind::Info, cx);
    }

    pub fn notify_toast_kind(
        &mut self,
        text: impl Into<String>,
        kind: ToastKind,
        cx: &mut Context<Self>,
    ) {
        self.toast = Some(Toast {
            text: text.into(),
            remaining_ms: TOAST_DURATION_MS,
            kind,
        });
        cx.notify();
    }

    pub fn notify_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.notify_toast(text, cx);
    }

    pub fn notify_key(&mut self, key: MessageKey, cx: &mut Context<Self>) {
        self.notify_key_kind(key, ToastKind::Info, cx);
    }

    pub fn notify_key_kind(&mut self, key: MessageKey, kind: ToastKind, cx: &mut Context<Self>) {
        let text = tr(self.locale, key).to_owned();
        self.notify_toast_kind(text, kind, cx);
    }

    pub fn dismiss_toast(&mut self, cx: &mut Context<Self>) {
        self.toast = None;
        cx.notify();
    }

    pub fn restart_for_update(&mut self, cx: &mut Context<Self>) {
        let Some(update) = self.pending_update.clone() else {
            return;
        };
        match updater::launch_apply_update(&update) {
            Ok(()) => {
                self.pending_update = None;
                cx.quit();
            }
            Err(error) => {
                updater::log_error(&format!("restart update failed: {error}"));
                self.notify_key_kind(
                    MessageKey::UpdateRestartFailed,
                    ToastKind::Error,
                    cx,
                );
            }
        }
    }

    pub fn skip_update_version(&mut self, cx: &mut Context<Self>) {
        let Some(update) = self.pending_update.clone() else {
            return;
        };
        match updater::skip_version(&update) {
            Ok(()) => {
                self.pending_update = None;
                cx.notify();
            }
            Err(error) => {
                updater::log_error(&format!("skip update failed: {error}"));
                self.notify_key_kind(MessageKey::UpdateSkipFailed, ToastKind::Error, cx);
            }
        }
    }

    fn poll_update_result(&mut self, cx: &mut Context<Self>) {
        loop {
            match self.update_rx.try_recv() {
                Ok(UpdateCheckOutcome::Ready(update)) => {
                    if self
                        .pending_update
                        .as_ref()
                        .map(|pending| pending.tag.as_str())
                        != Some(update.tag.as_str())
                    {
                        self.pending_update = Some(update);
                        cx.notify();
                    }
                }
                Ok(UpdateCheckOutcome::UpToDate) | Ok(UpdateCheckOutcome::Failed(_)) => {}
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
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

    pub fn tick(&mut self, delta_ms: u32, cx: &mut Context<Self>) -> bool {
        self.operations.tick(delta_ms);
        let mut needs_redraw = self.operations.has_visible();
        needs_redraw |= self.poll_scan_results();
        self.tick_online_search(delta_ms);
        needs_redraw |= self.poll_online_search();
        self.maybe_auto_load_more_online_results(cx);
        needs_redraw |= self.poll_online_jobs(cx);
        self.poll_update_result(cx);
        needs_redraw |= self.tick_playback(delta_ms, cx);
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
            needs_redraw = true;
        }
        if self.persistence.tick_lazy(delta_ms) {
            let snapshot = self.state_for_persistence();
            if self.persistence.tick_snapshot(&snapshot) == AutoSaveOutcome::Failed {
                self.toast = Some(Toast {
                    text: tr(self.locale, MessageKey::ToastAutosaveFailed).to_owned(),
                    remaining_ms: TOAST_DURATION_MS,
                    kind: ToastKind::Error,
                });
                needs_redraw = true;
            }
        }
        needs_redraw |= self.poll_system_commands(cx);
        self.sync_system_tray();
        needs_redraw
    }

    fn sync_system_tray(&self) {
        let (title, artist, album, track_id, duration_ms) = match self.state.current_track() {
            Some(track) => (
                track.title.clone(),
                track.artist.clone(),
                track.album.clone(),
                track.id.0 as u64,
                u64::from(track.duration_ms),
            ),
            None => (String::new(), String::new(), String::new(), 0, 0),
        };
        let tooltip = if !title.trim().is_empty() {
            trf(
                self.locale,
                MessageKey::TrayNowPlaying,
                &[("title", title.as_str())],
            )
        } else {
            tr(self.locale, MessageKey::TrayTooltip).to_owned()
        };
        self.system.update(TrayState {
            play_label: tr(self.locale, MessageKey::TrayPlay).to_owned(),
            pause_label: tr(self.locale, MessageKey::TrayPause).to_owned(),
            previous_label: tr(self.locale, MessageKey::TrayPrevious).to_owned(),
            next_label: tr(self.locale, MessageKey::TrayNext).to_owned(),
            shuffle_label: tr(
                self.locale,
                if self.state.playback.shuffle {
                    MessageKey::TrayShuffleOn
                } else {
                    MessageKey::TrayShuffleOff
                },
            )
            .to_owned(),
            show_label: tr(self.locale, MessageKey::TrayShow).to_owned(),
            quit_label: tr(self.locale, MessageKey::TrayQuit).to_owned(),
            tooltip,
            playing: self.state.playback.is_playing,
            shuffle: self.state.playback.shuffle,
            title,
            artist,
            album,
            track_id,
            duration_ms,
            position_ms: u64::from(self.state.playback.position_ms),
            volume_milli: (self.state.playback.volume.clamp(0.0, 1.0) * 1000.0).round() as u16,
        });
    }

    fn poll_system_commands(&mut self, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        while let Some(command) = self.system.try_recv() {
            changed = true;
            match command {
                SystemCommand::TogglePlayback => self.toggle_playback(cx),
                SystemCommand::Play => {
                    if !self.state.playback.is_playing {
                        self.toggle_playback(cx);
                    }
                }
                SystemCommand::Pause => {
                    if self.state.playback.is_playing {
                        self.toggle_playback(cx);
                    }
                }
                SystemCommand::NextTrack => self.next_track(cx),
                SystemCommand::PreviousTrack => self.previous_track(cx),
                SystemCommand::ToggleShuffle => self.toggle_shuffle(cx),
                SystemCommand::SetShuffle(shuffle) => {
                    if self.state.playback.shuffle != shuffle {
                        self.toggle_shuffle(cx);
                    }
                }
                SystemCommand::SetVolumeMilli(milli) => {
                    self.set_volume(f32::from(milli) / 1000.0, cx);
                }
                SystemCommand::Stop => {
                    if self.state.playback.is_playing {
                        self.toggle_playback(cx);
                    }
                    if self.state.playback.position_ms > 0 {
                        self.seek_to_ms(0, cx);
                    }
                }
                SystemCommand::Show => {
                    cx.activate(true);
                    let windows = cx.windows();
                    if let Some(handle) = windows.first().copied() {
                        let _ = handle.update(cx, |_, window, _| {
                            window.activate_window();
                        });
                    }
                }
                SystemCommand::Quit => cx.quit(),
            }
        }
        changed
    }

    fn apply_playback_to_engine(&self) {
        let Some(engine) = self.playback_engine.as_ref() else {
            return;
        };
        let Some(track_id) = self.state.playback.current_id() else {
            engine.stop();
            return;
        };
        let Some(path) = self.playback_path_for(track_id) else {
            engine.stop();
            return;
        };
        let (source_start_ms, track_duration_ms) = self
            .state
            .current_track()
            .map(|track| (u64::from(track.source_start_ms), u64::from(track.duration_ms)))
            .unwrap_or((0, 0));
        let playing = self.state.playback.is_playing;
        let position_ms = u64::from(self.state.playback.position_ms);
        let snapshot = engine.snapshot();
        let same_path = snapshot.current_path.as_deref() == Some(path.as_path())
            && snapshot.range_start_ms == source_start_ms;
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
                if source_start_ms > 0 {
                    engine.play_path_range(
                        &path,
                        source_start_ms,
                        (track_duration_ms > 0).then_some(track_duration_ms),
                    );
                } else if let Some(stream) = self.online_streams.get(&track_id).cloned() {
                    engine.play_path_streaming(&path, stream);
                } else {
                    engine.play_path(&path);
                }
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
        let Some(path) = self.playback_path_for(track_id) else {
            return;
        };
        let snapshot = engine.snapshot();
        if snapshot.current_path.as_deref() == Some(path.as_path()) {
            engine.seek_ms(u64::from(position_ms));
        }
    }

    fn poll_scan_results(&mut self) -> bool {
        let mut changed = false;
        while let Ok(progress) = self.scan_progress_rx.try_recv() {
            if self.scanning_local {
                let processed = progress
                    .scanned_files
                    .saturating_add(progress.skipped_files);
                self.scan_progress = Some(progress);
                self.operations
                    .set_processed(OperationKind::Scan, Some(processed));
                changed = true;
            }
        }
        while let Ok(outcome) = self.scan_rx.try_recv() {
            changed = true;
            self.scanning_local = false;
            self.scan_cancelling = false;
            self.scan_progress = None;
            self.scan_cancel = None;
            self.operations.finish(OperationKind::Scan);
            if outcome.report.cancelled {
                self.toast = Some(Toast {
                    text: tr(self.locale, MessageKey::ToastScanCancelled).to_owned(),
                    remaining_ms: TOAST_DURATION_MS,
                    kind: ToastKind::Info,
                });
                continue;
            }
            let issues = outcome.report.issues.len();
            let failed_paths = outcome
                .report
                .issues
                .iter()
                .map(|issue| issue.path.to_string_lossy().into_owned())
                .collect::<Vec<_>>();
            let cover_cache_dir = storage::default_cover_cache_dir();
            let mut cover_paths_by_source = HashMap::new();
            let incoming = outcome
                .report
                .tracks
                .into_iter()
                .map(|track| convert_engine_track(track, &cover_cache_dir))
                .map(|(path, track, cover_path)| {
                    if let Some(cover_path) = cover_path {
                        cover_paths_by_source
                            .insert(path.to_ascii_lowercase(), cover_path);
                    }
                    (path, track)
                })
                .collect::<Vec<_>>();
            let count = incoming.len();
            let before_current = self.state.playback.current_id();
            let was_playing = self.state.playback.is_playing;
            self.state
                .sync_local_tracks_preserving(incoming, outcome.roots, &failed_paths);
            self.missing_tracks.clear();
            self.local_covers.clear();
            for source in &self.state.library.local_sources {
                if let Some(cover_path) =
                    cover_paths_by_source.get(&source.path.to_ascii_lowercase())
                {
                    self.local_covers.insert(source.track_id, cover_path.clone());
                } else if let Some(cover_path) = source.cover_path.as_deref() {
                    let cover_path = PathBuf::from(cover_path);
                    if cover_path.is_file() {
                        self.local_covers.insert(source.track_id, cover_path);
                    }
                }
            }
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
            if outcome.notify_completion {
                self.toast = Some(Toast {
                    text,
                    remaining_ms: TOAST_DURATION_MS,
                    kind: ToastKind::Success,
                });
            }
        }
        changed
    }

    fn tick_playback(&mut self, _delta_ms: u32, cx: &mut Context<Self>) -> bool {
        let position_before = self.state.playback.position_ms;
        let playing_before = self.state.playback.is_playing;
        let current_before = self.state.playback.current_id();
        let (events, initial_snapshot) = match self.playback_engine.as_ref() {
            Some(engine) => (engine.drain_events(), Some(engine.snapshot())),
            None => return false,
        };
        let had_events = !events.is_empty();
        let mut ended_path: Option<PathBuf> = None;
        let mut error_message: Option<String> = None;
        let mut missing_path: Option<PathBuf> = None;
        let mut changed_duration: Option<(PathBuf, u64)> = None;
        for event in events {
            match event {
                PlayerEvent::TrackEnded { path } => ended_path = Some(path),
                PlayerEvent::TrackChanged {
                    path, duration_ms, ..
                } => changed_duration = Some((path, duration_ms)),
                PlayerEvent::Error { message, path } => {
                    if let Some(path) = path {
                        if !path.exists() {
                            missing_path = Some(path);
                        }
                    }
                    error_message = Some(message);
                }
                _ => {}
            }
        }
        if let Some((path, duration_ms)) = changed_duration {
            self.auto_skipped_tracks.clear();
            self.audio_error = None;
            if let Some(track_id) = self.state.playback.current_id() {
                let current_path = self.playback_path_for(track_id);
                if current_path
                    .as_deref()
                    .is_some_and(|current| paths_equal(current, &path))
                {
                    if let Some(track) = self
                        .state
                        .library
                        .tracks
                        .iter_mut()
                        .find(|track| track.id == track_id)
                    {
                        track.duration_ms = u32::try_from(duration_ms).unwrap_or(u32::MAX);
                    }
                }
            }
        }
        if let Some(path) = missing_path {
            if let Some(source) = self
                .state
                .library
                .local_sources
                .iter()
                .find(|source| paths_equal(Path::new(&source.path), &path))
            {
                self.missing_tracks.insert(source.track_id);
            }
        }
        if let Some(message) = error_message {
            let output_error = message.contains("audio output") || message.contains("output device");
            if output_error {
                self.audio_error = Some(message.clone());
                if self.state.playback.current_id().is_some() {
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
                    kind: ToastKind::Error,
                });
            } else if let Some(current_id) = self.state.playback.current_id()
                && self.state.playback.is_playing
                && (self.missing_tracks.contains(&current_id)
                    || self.online_tracks.contains_key(&current_id)
                    || self
                        .state
                        .library
                        .source_path(current_id)
                        .is_some_and(|path| !Path::new(path).exists()))
            {
                if !self.auto_skip_track(current_id, cx) {
                    let text = trf(
                        self.locale,
                        MessageKey::ToastPlaybackError,
                        &[("message", &message)],
                    );
                    self.notify_toast_kind(text, ToastKind::Error, cx);
                }
            } else {
                if self.state.playback.current_id().is_some() {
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
                    kind: ToastKind::Error,
                });
            }
        }
        if let Some(path) = ended_path {
            let current_path = self
                .state
                .playback
                .current_id()
                .and_then(|id| self.playback_path_for(id));
            if self.state.playback.is_playing && current_path.as_deref() == Some(path.as_path()) {
                self.state.next_track_automatic();
                if self.state.playback.is_playing {
                    self.prepare_current_or_skip(cx);
                } else {
                    self.apply_playback_to_engine();
                }
            }
        }
        let current_path = self
            .state
            .playback
            .current_id()
            .and_then(|id| self.playback_path_for(id));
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
        }
        had_events
            || position_before != self.state.playback.position_ms
            || playing_before != self.state.playback.is_playing
            || current_before != self.state.playback.current_id()
    }
}

fn attach_system_window(system: &SystemIntegration, window: &Window) {
    #[cfg(windows)]
    {
        use raw_window_handle::RawWindowHandle;
        if let Ok(handle) = raw_window_handle::HasWindowHandle::window_handle(window)
            && let RawWindowHandle::Win32(win32) = handle.as_raw()
        {
            system.attach_window(win32.hwnd.get());
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (system, window);
    }
}

fn track_for_display(track: &Track) -> Track {
    let mut display = track.clone();
    display.lyrics = Vec::new();
    display
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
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

fn spawn_local_scan(
    roots: Vec<String>,
    tx: Sender<ScanOutcome>,
    progress_tx: Sender<ScanProgress>,
    cancel: Arc<AtomicBool>,
    notify_completion: bool,
) -> bool {
    std::thread::Builder::new()
        .name("x-music-scan".to_owned())
        .spawn(move || {
            let paths = roots
                .iter()
                .map(PathBuf::from)
                .collect::<Vec<PathBuf>>();
            let report = x_music_engine::library::scan_roots_controlled(
                &paths,
                &ScanOptions::default(),
                Some(cancel.as_ref()),
                |progress| {
                    let _ = progress_tx.send(progress);
                },
            );
            let _ = tx.send(ScanOutcome {
                roots,
                report,
                notify_completion,
            });
        })
        .is_ok()
}

fn convert_engine_format(format: MediaFormat) -> AudioFormat {
    match format {
        MediaFormat::Flac => AudioFormat::Flac,
        MediaFormat::Mp3 => AudioFormat::Mp3,
        MediaFormat::Mp1 => AudioFormat::Mp1,
        MediaFormat::Mp2 => AudioFormat::Mp2,
        MediaFormat::Opus => AudioFormat::Opus,
        MediaFormat::Ape => AudioFormat::Ape,
        MediaFormat::WavPack => AudioFormat::WavPack,
        MediaFormat::Musepack => AudioFormat::Musepack,
        MediaFormat::Matroska => AudioFormat::Matroska,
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

fn normalize_match_text(value: &str) -> String {
    value
        .chars()
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn local_lyric_candidate_score(
    local_title: &str,
    local_artist: &str,
    local_album: &str,
    local_duration_ms: u32,
    candidate: &ProviderTrack,
) -> i32 {
    let title = normalize_match_text(local_title);
    let candidate_title = normalize_match_text(&candidate.title);
    if title.is_empty() || candidate_title.is_empty() {
        return 0;
    }
    let mut score = if candidate_title == title {
        120
    } else if candidate_title.contains(&title) || title.contains(&candidate_title) {
        60
    } else {
        return 0;
    };
    let artist = normalize_match_text(local_artist);
    let candidate_artist = normalize_match_text(&candidate.artist);
    if !artist.is_empty() && !candidate_artist.is_empty() {
        if artist == candidate_artist {
            score += 40;
        } else if artist.contains(&candidate_artist) || candidate_artist.contains(&artist) {
            score += 20;
        } else {
            score -= 30;
        }
    }
    let album = normalize_match_text(local_album);
    let candidate_album = normalize_match_text(&candidate.album);
    if !album.is_empty() && album == candidate_album {
        score += 15;
    }
    if local_duration_ms > 0 && candidate.duration_ms > 0 {
        let diff = candidate.duration_ms.abs_diff(u64::from(local_duration_ms));
        if diff <= 3_000 {
            score += 15;
        } else if diff <= 10_000 {
            score += 5;
        } else if diff > 60_000 {
            score -= 10;
        }
    }
    score
}

fn select_best_lyric_candidate<'a>(
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: u32,
    candidates: &'a [ProviderTrack],
) -> Option<&'a ProviderTrack> {
    let mut best: Option<(i32, &'a ProviderTrack)> = None;
    for candidate in candidates {
        let score = local_lyric_candidate_score(
            title,
            artist,
            album,
            duration_ms,
            candidate,
        );
        if score >= 60 && best.is_none_or(|(best_score, _)| score > best_score) {
            best = Some((score, candidate));
        }
    }
    best.map(|(_, candidate)| candidate)
}

fn cached_local_lyrics(path: &str, start_ms: u32, duration_ms: u32) -> Vec<LyricLine> {
    storage::load_cached_lyrics(Path::new(path), start_ms)
        .map(|(lyric, translation)| {
            convert_lyric_texts(&lyric, translation.as_deref(), duration_ms)
        })
        .unwrap_or_default()
}

fn convert_lyric_texts(
    lyric: &str,
    translation: Option<&str>,
    duration_ms: u32,
) -> Vec<LyricLine> {
    let parsed_original = parse_lyrics_text(lyric);
    let mut synced = parsed_original.synced;
    let unsynced = parsed_original.unsynced;
    if let Some(translation) = translation.filter(|text| !text.trim().is_empty()) {
        let parsed_translation = parse_lyrics_text(translation);
        if !parsed_translation.synced.is_empty() {
            merge_translations(&mut synced, &parsed_translation.synced);
        }
    }
    let parsed = TrackLyrics {
        synced,
        unsynced,
        source: LyricsSource::Embedded,
    };
    convert_engine_lyrics(parsed, duration_ms)
}

fn convert_online_lyrics(lyrics: ProviderLyrics, duration_ms: u32) -> Vec<LyricLine> {
    convert_lyric_texts(&lyrics.lyric, lyrics.translation.as_deref(), duration_ms)
}

fn provider_error_message(locale: Locale, code: ProviderErrorCode) -> String {
    let key = match code {
        ProviderErrorCode::NetworkUnavailable => MessageKey::ProviderErrorNetwork,
        ProviderErrorCode::RateLimited => MessageKey::ProviderErrorRateLimited,
        ProviderErrorCode::Timeout => MessageKey::ProviderErrorTimeout,
        ProviderErrorCode::NotFound => MessageKey::ProviderErrorNotFound,
        ProviderErrorCode::Unavailable => MessageKey::ProviderErrorUnavailable,
        ProviderErrorCode::InvalidResponse => MessageKey::ProviderErrorInvalidResponse,
        ProviderErrorCode::Cancelled
        | ProviderErrorCode::NotSupported
        | ProviderErrorCode::AuthRequired
        | ProviderErrorCode::Unknown => MessageKey::ProviderErrorOther,
    };
    tr(locale, key).to_owned()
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

fn cached_audio_ready(path: &Path) -> bool {
    !x_music_engine::streaming_marker_path(path).exists()
        && std::fs::metadata(path)
            .map(|metadata| metadata.is_file() && metadata.len() > 0)
            .unwrap_or(false)
}

fn audio_extension_from_url(url: &str, quality: Option<&str>) -> &'static str {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();
    if path.ends_with(".flac") {
        "flac"
    } else if path.ends_with(".m4a") || path.ends_with(".mp4") {
        "m4a"
    } else if path.ends_with(".aac") {
        "aac"
    } else if path.ends_with(".opus") {
        "opus"
    } else if path.ends_with(".ogg") || path.ends_with(".oga") {
        "ogg"
    } else if path.ends_with(".wv") {
        "wv"
    } else if path.ends_with(".mpc") || path.ends_with(".mp+") || path.ends_with(".mpp") {
        "mpc"
    } else if path.ends_with(".mka") || path.ends_with(".mkv") || path.ends_with(".webm") {
        "mka"
    } else if path.ends_with(".mp1") {
        "mp1"
    } else if path.ends_with(".mp2") {
        "mp2"
    } else if path.ends_with(".wav") {
        "wav"
    } else if quality.is_some_and(|value| value.eq_ignore_ascii_case("flac")) {
        "flac"
    } else {
        "mp3"
    }
}

fn format_for_audio_path(path: &Path) -> AudioFormat {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("flac") => AudioFormat::Flac,
        Some("m4a") | Some("mp4") => AudioFormat::M4a,
        Some("aac") => AudioFormat::Aac,
        Some("ogg") | Some("oga") => AudioFormat::Ogg,
        Some("opus") => AudioFormat::Opus,
        Some("mp1") => AudioFormat::Mp1,
        Some("mp2") => AudioFormat::Mp2,
        Some("wv") => AudioFormat::WavPack,
        Some("mpc") | Some("mp+") | Some("mpp") => AudioFormat::Musepack,
        Some("mka") | Some("mkv") | Some("webm") => AudioFormat::Matroska,
        Some("wav") => AudioFormat::Wav,
        Some("ape") => AudioFormat::Ape,
        Some("aiff") | Some("aif") => AudioFormat::Aiff,
        Some("caf") => AudioFormat::Caf,
        _ => AudioFormat::Mp3,
    }
}

fn convert_engine_track(
    track: EngineLibraryTrack,
    cover_cache_dir: &Path,
) -> (String, Track, Option<PathBuf>) {
    let path = track.path.to_string_lossy().to_string();
    let cover_path = track
        .cover
        .as_ref()
        .and_then(|cover| save_cover_to_cache(cover, cover_cache_dir));
    let duration_ms = u32::try_from(track.duration_ms).unwrap_or(u32::MAX);
    let source_start_ms = u32::try_from(track.source_start_ms).unwrap_or(u32::MAX);
    let mut lyrics = convert_engine_lyrics(track.lyrics, duration_ms);
    if lyrics.is_empty()
        && let Some((lyric, translation)) =
            storage::load_cached_lyrics(Path::new(&path), source_start_ms)
    {
        lyrics = convert_lyric_texts(&lyric, translation.as_deref(), duration_ms);
    }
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
        source_start_ms,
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
    (path, track, cover_path)
}

const MAX_CACHED_COVER_BYTES: usize = 32 * 1024 * 1024;

fn cover_extension(mime: &str, data: &[u8]) -> Option<&'static str> {
    let mime = mime.split(';').next().unwrap_or(mime).trim().to_ascii_lowercase();
    match mime.as_str() {
        "image/jpeg" | "image/jpg" => return Some("jpg"),
        "image/png" => return Some("png"),
        "image/webp" => return Some("webp"),
        "image/gif" => return Some("gif"),
        "image/bmp" => return Some("bmp"),
        _ => {}
    }
    if data.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        Some("png")
    } else if data.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("jpg")
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        Some("gif")
    } else if data.len() >= 12 && data.starts_with(b"RIFF") && &data[8..12] == b"WEBP" {
        Some("webp")
    } else if data.starts_with(b"BM") {
        Some("bmp")
    } else {
        None
    }
}

fn save_cover_to_cache(cover: &CoverArt, cache_dir: &Path) -> Option<PathBuf> {
    if cover.data.is_empty() || cover.data.len() > MAX_CACHED_COVER_BYTES {
        return None;
    }
    let extension = cover_extension(&cover.mime, &cover.data)?;
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in &cover.data {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    std::fs::create_dir_all(cache_dir).ok()?;
    let path = cache_dir.join(format!("cover-{hash:016x}.{extension}"));
    if std::fs::metadata(&path)
        .map(|meta| meta.len() == cover.data.len() as u64)
        .unwrap_or(false)
    {
        return Some(path);
    }
    let temp_path = cache_dir.join(format!(
        "cover-{hash:016x}-{}.tmp",
        std::process::id()
    ));
    std::fs::write(&temp_path, &cover.data).ok()?;
    if std::fs::rename(&temp_path, &path).is_err() {
        let _ = std::fs::remove_file(&temp_path);
        if !std::fs::metadata(&path)
            .map(|meta| meta.len() == cover.data.len() as u64)
            .unwrap_or(false)
        {
            return None;
        }
    }
    Some(path)
}

fn input_style(theme: &Theme) -> InputStyle {
    InputStyle {
        font: theme.ui_font(450.0),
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
        {
            self.schedule_queue_focus_return(window, cx);
        }
        let content_scroll = self.content_scroll.clone();
        let main_focus = self.main_focus.clone();
        let background = components::background::render(&theme, metrics.sidebar_width);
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
            .on_mouse_move(cx.listener(|app, event: &MouseMoveEvent, _, cx| {
                if app.scrollbar_drag.is_some()
                    && event.pressed_button == Some(MouseButton::Left)
                {
                    app.drag_scrollbar_to(f32::from(event.position.y), cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|app, _, _, cx| app.end_scrollbar_drag(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|app, _, _, cx| app.end_scrollbar_drag(cx)),
            )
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
                    app.toggle_settings(window, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &GoBack, window, cx| {
                if app.global_shortcut_allowed(window, cx) {
                    app.back(window, cx);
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
            .on_action(cx.listener(|app, _: &OpenAboutApp, window, cx| {
                if app.state.route != Route::Settings {
                    app.toggle_settings(window, cx);
                }
                app.set_settings_section(SettingsSection::About, cx);
            }))
            .on_action(cx.listener(|_app, _: &QuitApp, _window, cx| {
                cx.quit();
            }))
            .on_action(cx.listener(|_app, _: &HideApp, _window, cx| {
                cx.hide();
            }))
            .on_action(cx.listener(|_app, _: &MinimizeWindow, window, _cx| {
                window.minimize_window();
            }))
            .on_action(cx.listener(|_app, _: &ZoomWindow, window, _cx| {
                window.zoom_window();
            }))
            .on_action(cx.listener(|_app, _: &ToggleFullscreen, window, _cx| {
                window.toggle_fullscreen();
            }))
            .on_action(cx.listener(|_app, _: &CloseWindow, window, _cx| {
                window.remove_window();
            }))
            .child(background)
            .child(components::titlebar::render(self, window, cx));

        let mut middle = div()
            .relative()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_row()
            .overflow_hidden()
            .child(components::sidebar::render(self, window, cx));

        let content = if self.lyrics_open {
            div()
                .relative()
                .flex()
                .flex_1()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .h_full()
                .flex_col()
                .child(components::lyrics_panel::render(self, window, cx))
        } else {
            let page = div()
                .id("xmusic-page")
                .w_full()
                .min_w(px(0.0))
                .child(components::pages::render(self, window, cx));
            let page = components::enter_rise(
                route_page_animation_id(self.state.route),
                page,
                4.0,
                140,
            );
            let content_scroll_area = div()
                .id("xmusic-content-scroll")
                .flex_1()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .w_full()
                .h_full()
                .overflow_y_scroll()
                .track_scroll(&content_scroll)
                .on_scroll(cx.listener(|_app, _event, _window, cx| cx.notify()))
                .child(page);
            div()
                .relative()
                .flex()
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .flex_col()
                .child(content_scroll_area)
                .children(components::scrollbar::vertical(
                    self,
                    cx,
                    "xmusic-content-scrollbar",
                    &content_scroll,
                    &theme,
                    2.0,
                    4.0,
                ))
        };

        let main_area = div()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .flex()
            .flex_row()
            .overflow_hidden()
            .child(content);
        middle = middle.child(main_area);
        root = root
            .child(middle)
            .child(components::player_dock::render(self, window, cx));

        if self.create_open {
            root = root.child(components::create_playlist::render(self, window, cx));
        }

        root.child(components::overlays::render(self, window, cx))
    }
}

impl Drop for XMusicApp {
    fn drop(&mut self) {
        if let Some(engine) = self.playback_engine.as_mut() {
            engine.shutdown();
        }
        let state = self.state_for_persistence();
        let _ = self.persistence.flush(&state);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ListFocusMove, cached_audio_ready, convert_engine_lyrics, list_focus_move_for_key,
        list_focus_target, next_modal_focus_index, save_cover_to_cache,
        select_best_lyric_candidate, should_restore_queue_focus, sync_recent_view_snapshot,
    };
    use gpui::Modifiers;
    use x_music_core::{LyricLine, Route, TrackId};
    use x_music_engine::{CoverArt, ProviderTrack, TrackLyrics};

    #[test]
    fn modal_focus_cycle_empty_list_has_no_target() {
        assert_eq!(next_modal_focus_index(None, 0, false), None);
        assert_eq!(next_modal_focus_index(Some(0), 0, true), None);
    }

    #[test]
    fn recent_view_snapshot_refreshes_when_the_page_is_loaded_again() {
        let mut recent_ids = vec![TrackId(2), TrackId(1), TrackId(3)];
        let mut snapshot = None;
        sync_recent_view_snapshot(Route::Recent, &recent_ids, &mut snapshot);
        assert_eq!(snapshot, Some(recent_ids.clone()));

        recent_ids.retain(|id| *id != TrackId(3));
        recent_ids.insert(0, TrackId(3));
        assert_eq!(
            snapshot,
            Some(vec![TrackId(2), TrackId(1), TrackId(3)])
        );

        sync_recent_view_snapshot(Route::Library, &recent_ids, &mut snapshot);
        assert_eq!(snapshot, None);
        sync_recent_view_snapshot(Route::Recent, &recent_ids, &mut snapshot);
        assert_eq!(snapshot, Some(recent_ids));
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
        assert!(should_restore_queue_focus(false, false, true));
        assert!(!should_restore_queue_focus(true, false, true));
        assert!(!should_restore_queue_focus(false, true, true));
        assert!(!should_restore_queue_focus(false, false, false));
        assert!(!should_restore_queue_focus(true, true, false));
    }

    #[test]
    fn cover_cache_writes_valid_images_deterministically() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "x-music-cover-cache-test-{}-{unique}",
            std::process::id()
        ));
        let png = CoverArt {
            mime: "image/png".to_owned(),
            data: vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3, 4],
        };
        let first = save_cover_to_cache(&png, &dir).expect("valid png is cached");
        let second = save_cover_to_cache(&png, &dir).expect("repeat cache hit");
        assert_eq!(first, second);
        assert_eq!(first.extension().and_then(|ext| ext.to_str()), Some("png"));
        assert_eq!(std::fs::read(&first).expect("cover readable"), png.data);

        let sniffed = CoverArt {
            mime: "application/octet-stream".to_owned(),
            data: vec![0xff, 0xd8, 0xff, 0xe0, 9, 9],
        };
        let sniffed_path = save_cover_to_cache(&sniffed, &dir).expect("jpeg magic sniffed");
        assert_eq!(sniffed_path.extension().and_then(|ext| ext.to_str()), Some("jpg"));

        assert!(save_cover_to_cache(
            &CoverArt {
                mime: "image/png".to_owned(),
                data: Vec::new(),
            },
            &dir
        )
        .is_none());
        assert!(save_cover_to_cache(
            &CoverArt {
                mime: "application/octet-stream".to_owned(),
                data: vec![1, 2, 3],
            },
            &dir
        )
        .is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn engine_lyrics_mapping_preserves_synced_and_spreads_plain_text() {
        let synced = TrackLyrics {
            synced: vec![LyricLine {
                at_ms: 1_200,
                original: "Hello".to_owned(),
                translation: Some("你好".to_owned()),
            }],
            unsynced: Some("ignored when synced".to_owned()),
            source: x_music_engine::LyricsSource::SidecarLrc,
        };
        let mapped = convert_engine_lyrics(synced, 4_000);
        assert_eq!(mapped.len(), 1);
        assert_eq!(mapped[0].at_ms, 1_200);
        assert_eq!(mapped[0].translation.as_deref(), Some("你好"));

        let plain = TrackLyrics {
            synced: Vec::new(),
            unsynced: Some("  First line\n\nSecond line\nThird line ".to_owned()),
            source: x_music_engine::LyricsSource::SidecarTxt,
        };
        let mapped = convert_engine_lyrics(plain, 3_000);
        assert_eq!(mapped.len(), 3);
        assert_eq!(mapped[0].at_ms, 0);
        assert_eq!(mapped[1].at_ms, 1_000);
        assert_eq!(mapped[2].at_ms, 2_000);
        assert_eq!(mapped[2].original, "Third line");

        let empty = TrackLyrics {
            synced: Vec::new(),
            unsynced: Some("  \n ".to_owned()),
            source: x_music_engine::LyricsSource::SidecarTxt,
        };
        assert!(convert_engine_lyrics(empty, 3_000).is_empty());
    }

    #[test]
    fn local_lyric_candidate_prefers_matching_title_and_artist() {
        let candidate = |id: &str, title: &str, artist: &str, duration_ms: u64| ProviderTrack {
            id: id.to_owned(),
            title: title.to_owned(),
            artist: artist.to_owned(),
            album: "叶惠美".to_owned(),
            duration_ms,
            cover_url: None,
            available_qualities: Vec::new(),
            explicit: false,
        };
        let candidates = vec![
            candidate("other", "Another Song", "周杰伦", 260_000),
            candidate("wrong-artist", "晴天", "Other Artist", 260_000),
            candidate("live", "晴天 (Live)", "周杰伦", 261_000),
        ];
        let picked = select_best_lyric_candidate("晴天", "周杰伦", "叶惠美", 260_000, &candidates)
            .expect("matching candidate");
        assert_eq!(picked.id, "live");
        assert!(select_best_lyric_candidate("不存在", "周杰伦", "", 260_000, &candidates).is_none());
    }

    #[test]
    fn cached_audio_ready_rejects_in_progress_downloads() {
        let dir = std::env::temp_dir().join(format!(
            "x-music-cache-ready-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("online-0123456789abcdef.mp3");
        std::fs::write(&path, b"partial").unwrap();
        assert!(cached_audio_ready(&path));
        std::fs::write(x_music_engine::streaming_marker_path(&path), b"").unwrap();
        assert!(!cached_audio_ready(&path));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
