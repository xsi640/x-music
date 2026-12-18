use std::time::Duration;

use gpui::{
    AppContext as _, Context, Entity, FocusHandle, Render, ScrollHandle, Subscription, Task,
    Window, actions, div, prelude::*, px,
};
use x_music_core::{
    AppState, Playlist, PlaylistId, RepeatMode, Route, SearchFilter, SearchResults, ThemeId, Track,
    TrackId,
};
use x_music_i18n::{
    Locale, MessageKey, Region, format_media_duration, format_relative_days, format_total_duration,
    tr, trf,
};

use crate::{
    components,
    responsive::{Breakpoint, LayoutMetrics, layout_for_width},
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

pub struct XMusicApp {
    pub state: AppState,
    pub width: f32,
    pub theme: Theme,
    pub locale: Locale,
    pub search_input: Entity<TextInput>,
    pub create_name_input: Entity<TextInput>,
    pub create_desc_input: Entity<TextInput>,
    pub create_filter_input: Entity<TextInput>,
    pub query: String,
    pub create_filter: String,
    pub lyrics_translation: bool,
    pub lyrics_open: bool,
    pub lyrics_follow: bool,
    pub lyrics_last_active: usize,
    pub seek_dragging: bool,
    pub last_volume: f32,
    pub queue_open: bool,
    pub create_open: bool,
    pub add_to_playlist_for: Option<TrackId>,
    pub toast: Option<Toast>,
    pub create_error: Option<MessageKey>,
    pub selected_create_tracks: Vec<TrackId>,
    pub search_filter: SearchFilter,
    pub library_filter: LibraryFilter,
    pub content_scroll: ScrollHandle,
    pub lyrics_scroll: ScrollHandle,
    pub queue_scroll: ScrollHandle,
    pub create_scroll: ScrollHandle,
    pub main_focus: FocusHandle,
    pub _task: Task<()>,
    pub _subscriptions: Vec<Subscription>,
}

impl XMusicApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = AppState::demo();
        let last_volume = state.playback.volume.max(0.5);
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
        let viewport_width = f32::from(window.viewport_size().width);
        let width = if viewport_width > 0.0 {
            viewport_width
        } else {
            1_120.0
        };
        let metrics = layout_for_width(width);
        let input_style = input_style(&theme);
        let create_style = create_input_style(&theme);

        let search_input = cx.new(|cx| {
            TextInput::new(tr(locale, MessageKey::TitleSearchPlaceholder), input_style.clone(), cx)
        });
        let create_name_input = cx.new(|cx| {
            TextInput::new(tr(locale, MessageKey::CreateNamePlaceholder), create_style.clone(), cx)
        });
        let create_desc_input = cx.new(|cx| {
            TextInput::new(
                tr(locale, MessageKey::CreateDescriptionPlaceholder),
                create_style.clone(),
                cx,
            )
        });
        let create_filter_input = cx.new(|cx| {
            TextInput::new(
                tr(locale, MessageKey::CreateSearchTracksPlaceholder),
                input_style.clone(),
                cx,
            )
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
        let create_name_subscription = cx.observe(&create_name_input, |this, _input, cx| {
            if this.create_error.is_some() {
                this.create_error = None;
            }
            cx.notify();
        });
        let create_desc_subscription = cx.observe(&create_desc_input, |this, _input, cx| {
            if this.create_error.is_some() {
                this.create_error = None;
            }
            cx.notify();
        });
        let bounds_subscription = cx.observe_window_bounds(window, |this, window, cx| {
            let width = f32::from(window.viewport_size().width);
            if width > 0.0 && (this.width - width).abs() > f32::EPSILON {
                this.width = width;
                cx.notify();
            }
        });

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
            theme,
            locale,
            search_input,
            create_name_input,
            create_desc_input,
            create_filter_input,
            query: String::new(),
            create_filter: String::new(),
            lyrics_translation: false,
            lyrics_open: !metrics.lyrics_as_drawer,
            lyrics_follow: true,
            lyrics_last_active: 0,
            seek_dragging: false,
            last_volume,
            queue_open: false,
            create_open: false,
            add_to_playlist_for: None,
            toast: None,
            create_error: None,
            selected_create_tracks: Vec::new(),
            search_filter: SearchFilter::All,
            library_filter: LibraryFilter::All,
            content_scroll: ScrollHandle::new(),
            lyrics_scroll: ScrollHandle::new(),
            queue_scroll: ScrollHandle::new(),
            create_scroll: ScrollHandle::new(),
            main_focus: cx.focus_handle(),
            _task: task,
            _subscriptions: vec![
                search_subscription,
                create_filter_subscription,
                create_name_subscription,
                create_desc_subscription,
                bounds_subscription,
            ],
        }
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    pub fn locale(&self) -> Locale {
        self.locale
    }

    pub fn metrics(&self) -> LayoutMetrics {
        layout_for_width(self.width)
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
        cx.notify();
    }

    pub fn play_playlist(&mut self, id: PlaylistId, start: usize, cx: &mut Context<Self>) {
        self.state.play_playlist(&id, start);
        cx.notify();
    }

    pub fn toggle_playback(&mut self, cx: &mut Context<Self>) {
        self.state.toggle_current_playback();
        cx.notify();
    }

    pub fn next_track(&mut self, cx: &mut Context<Self>) {
        self.state.next_track();
        cx.notify();
    }

    pub fn previous_track(&mut self, cx: &mut Context<Self>) {
        self.state.previous_track();
        cx.notify();
    }

    pub fn seek_fraction(&mut self, fraction: f32, cx: &mut Context<Self>) {
        let Some(duration_ms) = self.state.current_track().map(|track| track.duration_ms) else {
            return;
        };
        self.state.playback.seek_fraction(fraction, duration_ms);
        cx.notify();
    }

    pub fn set_volume(&mut self, volume: f32, cx: &mut Context<Self>) {
        self.state.playback.volume = volume.clamp(0.0, 1.0);
        cx.notify();
    }

    pub fn adjust_volume(&mut self, delta: f32, cx: &mut Context<Self>) {
        let volume = (self.state.playback.volume + delta).clamp(0.0, 1.0);
        self.set_volume(volume, cx);
    }

    pub fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        if self.state.playback.volume > 0.0 {
            self.last_volume = self.state.playback.volume;
            self.set_volume(0.0, cx);
        } else {
            self.set_volume(self.last_volume, cx);
        }
    }

    pub fn seek_relative_ms(&mut self, delta_ms: i64, cx: &mut Context<Self>) {
        let position = self.state.playback.position_ms as i64 + delta_ms;
        self.seek_to_ms(position.clamp(0, u32::MAX as i64) as u32, cx);
    }

    /// Whether a text input owns keyboard focus. Global shortcuts must not
    /// steal keys from the IME or from ordinary text editing.
    pub fn keyboard_target_is_text(&self, window: &Window, cx: &Context<Self>) -> bool {
        self.search_input.read(cx).is_focused(window)
            || self.create_name_input.read(cx).is_focused(window)
            || self.create_desc_input.read(cx).is_focused(window)
            || self.create_filter_input.read(cx).is_focused(window)
    }

    /// True only while the focused text input is in an IME composition.
    pub fn ime_is_composing(&self, window: &Window, cx: &Context<Self>) -> bool {
        for input in [
            &self.search_input,
            &self.create_name_input,
            &self.create_desc_input,
            &self.create_filter_input,
        ] {
            let input = input.read(cx);
            if input.is_focused(window) {
                return input.is_composing();
            }
        }
        false
    }

    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.navigate(Route::Search, cx);
        self.search_input.update(cx, |input, cx| input.focus(window, cx));
    }

    pub fn close_topmost_overlay(&mut self, cx: &mut Context<Self>) {
        if self.create_open {
            self.close_create_playlist(cx);
        } else if self.add_to_playlist_for.is_some() {
            self.close_add_to_playlist(cx);
        } else if self.queue_open {
            self.toggle_queue(cx);
        } else if self.metrics().lyrics_as_drawer && self.lyrics_open {
            self.set_lyrics_open(false, cx);
        }
    }

    pub fn submit_topmost_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.create_open {
            self.submit_create_playlist(window, cx);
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
        }
        cx.notify();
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
        self.create_open = true;
        self.queue_open = false;
        self.add_to_playlist_for = None;
        self.create_error = None;
        self.create_name_input.update(cx, |input, cx| {
            input.focus_and_select_all(window, cx);
        });
        cx.notify();
    }

    pub fn close_create_playlist(&mut self, cx: &mut Context<Self>) {
        self.create_open = false;
        self.create_error = None;
        cx.notify();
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
        self.create_open = false;

        let toast = trf(
            self.locale,
            MessageKey::ToastPlaylistCreated,
            &[("name", trimmed_name)],
        );
        self.notify_toast(toast, cx);
        true
    }

    pub fn open_add_to_playlist(&mut self, track_id: TrackId, cx: &mut Context<Self>) {
        self.add_to_playlist_for = Some(track_id);
        self.queue_open = false;
        cx.notify();
    }

    pub fn close_add_to_playlist(&mut self, cx: &mut Context<Self>) {
        self.add_to_playlist_for = None;
        cx.notify();
    }

    pub fn add_track_to_playlist(&mut self, playlist_id: PlaylistId, cx: &mut Context<Self>) {
        let Some(track_id) = self.add_to_playlist_for else {
            return;
        };
        let Some(playlist_name) = self
            .state
            .playlist(&playlist_id)
            .map(|playlist| playlist.name.clone())
        else {
            return;
        };
        let added = self.state.add_track_to_playlist(&playlist_id, track_id);
        self.add_to_playlist_for = None;
        let key = if added {
            MessageKey::ToastAddedToPlaylist
        } else {
            MessageKey::ToastAlreadyInPlaylist
        };
        let message = trf(self.locale, key, &[("name", &playlist_name)]);
        self.notify_toast(message, cx);
    }

    pub fn open_queue(&mut self, cx: &mut Context<Self>) {
        self.queue_open = true;
        if self.metrics().lyrics_as_drawer {
            self.lyrics_open = false;
        }
        cx.notify();
    }

    pub fn close_queue(&mut self, cx: &mut Context<Self>) {
        self.queue_open = false;
        cx.notify();
    }

    pub fn toggle_queue(&mut self, cx: &mut Context<Self>) {
        if self.queue_open {
            self.close_queue(cx);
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
        let search_placeholder = tr(self.locale, MessageKey::TitleSearchPlaceholder);
        let name_placeholder = tr(self.locale, MessageKey::CreateNamePlaceholder);
        let description_placeholder = tr(self.locale, MessageKey::CreateDescriptionPlaceholder);
        let filter_placeholder = tr(self.locale, MessageKey::CreateSearchTracksPlaceholder);

        self.search_input.update(cx, |input, cx| {
            input.set_style(style.clone(), cx);
            input.set_placeholder(search_placeholder, cx);
        });
        self.create_name_input.update(cx, |input, cx| {
            input.set_style(create_style.clone(), cx);
            input.set_placeholder(name_placeholder, cx);
        });
        self.create_desc_input.update(cx, |input, cx| {
            input.set_style(create_style, cx);
            input.set_placeholder(description_placeholder, cx);
        });
        self.create_filter_input.update(cx, |input, cx| {
            input.set_style(style, cx);
            input.set_placeholder(filter_placeholder, cx);
        });
    }

    pub fn tick(&mut self, delta_ms: u32) {
        self.state.tick(delta_ms);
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
    }
}

fn input_style(theme: &Theme) -> InputStyle {
    InputStyle {
        text: theme.text,
        placeholder: theme.text_faint,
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
            .on_action(cx.listener(|app, _: &TogglePlayback, window, cx| {
                if !app.keyboard_target_is_text(window, cx) {
                    app.toggle_playback(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &NextTrack, window, cx| {
                if !app.keyboard_target_is_text(window, cx) {
                    app.next_track(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &PreviousTrack, window, cx| {
                if !app.keyboard_target_is_text(window, cx) {
                    app.previous_track(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &ToggleMute, window, cx| {
                if !app.keyboard_target_is_text(window, cx) {
                    app.toggle_mute(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &ToggleLyrics, window, cx| {
                if !app.keyboard_target_is_text(window, cx) {
                    let next = !app.lyrics_open;
                    app.set_lyrics_open(next, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &ToggleQueue, window, cx| {
                if !app.keyboard_target_is_text(window, cx) {
                    app.toggle_queue(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &OpenSearch, window, cx| {
                app.focus_search(window, cx);
            }))
            .on_action(cx.listener(|app, _: &CreatePlaylist, window, cx| {
                app.open_create_playlist(window, cx);
            }))
            .on_action(cx.listener(|app, _: &OpenSettings, _, cx| {
                app.navigate(Route::Settings, cx);
            }))
            .on_action(cx.listener(|app, _: &GoBack, window, cx| {
                if !app.keyboard_target_is_text(window, cx) {
                    app.back(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &GoForward, window, cx| {
                if !app.keyboard_target_is_text(window, cx) {
                    app.forward(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &SeekForward, window, cx| {
                if !app.keyboard_target_is_text(window, cx) {
                    app.seek_relative_ms(5_000, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &SeekBackward, window, cx| {
                if !app.keyboard_target_is_text(window, cx) {
                    app.seek_relative_ms(-5_000, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &CloseModal, window, cx| {
                if !app.ime_is_composing(window, cx) {
                    app.close_topmost_overlay(cx);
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
