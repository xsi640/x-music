#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

mod persistence;

pub use persistence::{
    MAX_CROSSFADE_MS, PERSISTED_STATE_SCHEMA_VERSION, PersistedState, PersistenceError,
    restore_state, sanitize_state,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TrackId(pub u32);

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlaylistId(pub String);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CoverId {
    #[default]
    Polaris,
    Night,
    Tidal,
    Orbit,
    Amber,
    Rain,
    Signal,
    Static,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AudioFormat {
    #[default]
    Flac,
    Alac,
    Mp3,
    Mp1,
    Mp2,
    Opus,
    Ape,
    WavPack,
    Musepack,
    Matroska,
    Wav,
    Ogg,
    Aac,
    M4a,
    Aiff,
    Caf,
}

impl AudioFormat {
    pub const ALL: [Self; 16] = [
        Self::Flac,
        Self::Alac,
        Self::Mp3,
        Self::Mp1,
        Self::Mp2,
        Self::Opus,
        Self::Ape,
        Self::WavPack,
        Self::Musepack,
        Self::Matroska,
        Self::Wav,
        Self::Ogg,
        Self::Aac,
        Self::M4a,
        Self::Aiff,
        Self::Caf,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Flac => "FLAC",
            Self::Alac => "ALAC",
            Self::Mp3 => "MP3",
            Self::Mp1 => "MP1",
            Self::Mp2 => "MP2",
            Self::Opus => "OPUS",
            Self::Ape => "APE",
            Self::WavPack => "WV",
            Self::Musepack => "MPC",
            Self::Matroska => "MKA",
            Self::Wav => "WAV",
            Self::Ogg => "OGG",
            Self::Aac => "AAC",
            Self::M4a => "M4A",
            Self::Aiff => "AIFF",
            Self::Caf => "CAF",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LyricLine {
    pub at_ms: u32,
    pub original: String,
    pub translation: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub id: TrackId,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u32,
    pub format: AudioFormat,
    pub bit_depth: Option<u16>,
    pub sample_rate_khz: Option<u16>,
    pub year: u16,
    pub genre: String,
    pub cover: CoverId,
    pub liked: bool,
    pub local: bool,
    pub added_days_ago: u16,
    pub lyrics: Vec<LyricLine>,
    /// Offset of this logical track within its source file (used by CUE splits).
    #[serde(default)]
    pub source_start_ms: u32,
}

impl Track {
    pub fn duration_secs(&self) -> u32 {
        self.duration_ms / 1000
    }

    pub fn active_lyric_index(&self, position_ms: u32) -> usize {
        self.lyrics
            .iter()
            .rposition(|line| line.at_ms <= position_ms)
            .unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaylistKind {
    Curated,
    #[default]
    User,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Playlist {
    pub id: PlaylistId,
    pub name: String,
    pub description: String,
    pub curator: String,
    pub track_ids: Vec<TrackId>,
    pub tags: Vec<String>,
    pub updated_days_ago: u16,
    pub kind: PlaylistKind,
}

impl Playlist {
    pub fn total_duration_ms(&self, tracks: &[Track]) -> u32 {
        self.track_ids
            .iter()
            .filter_map(|id| tracks.iter().find(|track| track.id == *id))
            .map(|track| track.duration_ms)
            .sum()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThemeId {
    #[default]
    AuroraGlass,
    NeonPulse,
    VinylAtelier,
    EditorialMono,
}

impl ThemeId {
    pub const ALL: [Self; 4] = [
        Self::AuroraGlass,
        Self::NeonPulse,
        Self::VinylAtelier,
        Self::EditorialMono,
    ];

    pub const fn next(self) -> Self {
        match self {
            Self::AuroraGlass => Self::NeonPulse,
            Self::NeonPulse => Self::VinylAtelier,
            Self::VinylAtelier => Self::EditorialMono,
            Self::EditorialMono => Self::AuroraGlass,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(deserialize_with = "crate::persistence::deserialize_theme_or_default")]
    pub theme: ThemeId,
    pub interface_locale: Option<String>,
    pub follow_system_locale: bool,
    pub reduce_motion: bool,
    #[serde(deserialize_with = "crate::persistence::deserialize_crossfade_ms")]
    pub crossfade_ms: u16,
    /// Optional custom directory for downloaded online audio cache.
    pub online_cache_dir: Option<String>,
    /// Explicit opt-in map for optional online providers, keyed by stable provider id.
    pub provider_preferences: BTreeMap<String, bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeId::AuroraGlass,
            interface_locale: None,
            follow_system_locale: true,
            reduce_motion: false,
            crossfade_ms: 0,
            online_cache_dir: None,
            provider_preferences: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Route {
    #[default]
    Discover,
    Search,
    Library,
    Playlists,
    Playlist,
    Recent,
    Favorites,
    Local,
    Settings,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaybackSession {
    pub queue: Vec<TrackId>,
    pub queue_index: usize,
    pub is_playing: bool,
    pub position_ms: u32,
    pub volume: f32,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub context_playlist: Option<PlaylistId>,
    #[serde(default)]
    pub shuffle_history: Vec<u32>,
    #[serde(default)]
    pub shuffle_seed: u64,
}

impl Default for PlaybackSession {
    fn default() -> Self {
        Self {
            queue: Vec::new(),
            queue_index: 0,
            is_playing: false,
            position_ms: 0,
            volume: 0.68,
            shuffle: false,
            repeat: RepeatMode::Off,
            context_playlist: None,
            shuffle_history: Vec::new(),
            shuffle_seed: 0,
        }
    }
}

static SHUFFLE_NONCE: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

fn advance_shuffle_seed(seed: u64) -> u64 {
    let mut value = seed ^ (seed >> 12);
    value ^= value << 25;
    value ^= value >> 27;
    value.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

impl PlaybackSession {
    pub fn current_id(&self) -> Option<TrackId> {
        self.queue.get(self.queue_index).copied()
    }

    pub fn set_queue(&mut self, queue: Vec<TrackId>, start: usize, playlist: Option<PlaylistId>) {
        if queue.is_empty() {
            return;
        }
        self.queue = queue;
        self.queue_index = start.min(self.queue.len() - 1);
        self.position_ms = 0;
        self.is_playing = true;
        self.context_playlist = playlist;
        self.shuffle_history.clear();
        if self.shuffle {
            self.seed_shuffle();
        }
    }

    pub fn remove_queue_index(&mut self, index: usize) -> bool {
        if index >= self.queue.len() {
            return false;
        }
        let was_current = index == self.queue_index;
        self.queue.remove(index);
        if self.queue.is_empty() {
            self.queue_index = 0;
            self.position_ms = 0;
            self.is_playing = false;
            self.context_playlist = None;
            self.shuffle_history.clear();
        } else {
            if was_current {
                self.queue_index = self.queue_index.min(self.queue.len() - 1);
                self.position_ms = 0;
            } else if index < self.queue_index {
                self.queue_index -= 1;
            }
            self.shuffle_history.clear();
            if self.shuffle {
                self.seed_shuffle();
            }
        }
        true
    }

    pub fn clear_queue(&mut self) {
        self.queue.clear();
        self.queue_index = 0;
        self.position_ms = 0;
        self.is_playing = false;
        self.context_playlist = None;
        self.shuffle_history.clear();
    }

    pub fn play_track(&mut self, id: TrackId, tracks: &[Track]) -> bool {
        if !tracks.iter().any(|track| track.id == id) {
            return false;
        }
        if self.current_id() == Some(id) {
            self.is_playing = true;
            return true;
        }
        let queue = tracks.iter().map(|track| track.id).collect();
        let Some(index) = tracks.iter().position(|track| track.id == id) else {
            return false;
        };
        self.set_queue(queue, index, None);
        true
    }

    pub fn toggle(&mut self) {
        if self.current_id().is_some() {
            self.is_playing = !self.is_playing;
        }
    }

    fn seed_shuffle(&mut self) {
        let nonce = SHUFFLE_NONCE.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
        self.shuffle_seed = advance_shuffle_seed(
            nonce ^ (self.queue_index as u64).rotate_left(17) ^ (self.queue.len() as u64),
        );
        self.shuffle_history.clear();
        if !self.queue.is_empty() {
            self.shuffle_history.push(self.queue_index as u32);
        }
    }

    pub fn set_shuffle(&mut self, enabled: bool) {
        if self.shuffle == enabled {
            return;
        }
        self.shuffle = enabled;
        if enabled {
            self.seed_shuffle();
        } else {
            self.shuffle_history.clear();
        }
    }

    fn shuffled_next_index(&mut self, len: usize, automatic: bool) -> Option<usize> {
        if len <= 1 {
            return None;
        }
        let mut candidates = (0..len)
            .filter(|index| !self.shuffle_history.contains(&(*index as u32)))
            .collect::<Vec<_>>();
        if candidates.is_empty() {
            if automatic && self.repeat != RepeatMode::All {
                return None;
            }
            self.shuffle_history.clear();
            if self.queue_index < len {
                self.shuffle_history.push(self.queue_index as u32);
            }
            candidates = (0..len)
                .filter(|index| *index != self.queue_index)
                .collect();
        }
        if candidates.is_empty() {
            return None;
        }
        self.shuffle_seed = advance_shuffle_seed(self.shuffle_seed ^ len as u64);
        let position = (self.shuffle_seed as usize) % candidates.len();
        Some(candidates.swap_remove(position))
    }

    pub fn next(&mut self, tracks: &[Track]) {
        self.next_with_mode(tracks, true);
    }

    pub fn next_manual(&mut self, tracks: &[Track]) {
        self.next_with_mode(tracks, false);
    }

    fn next_with_mode(&mut self, tracks: &[Track], automatic: bool) {
        if self.queue.is_empty() {
            return;
        }
        if automatic && self.repeat == RepeatMode::One {
            self.position_ms = 0;
            self.is_playing = true;
            return;
        }
        if self.shuffle {
            let len = self.queue.len();
            if let Some(index) = self.shuffled_next_index(len, automatic) {
                self.queue_index = index;
                self.shuffle_history.push(index as u32);
                self.position_ms = 0;
                self.is_playing = true;
                return;
            }
            if self.repeat == RepeatMode::All {
                self.queue_index = 0;
                self.position_ms = 0;
                self.is_playing = true;
                return;
            }
            let Some(current) = self.current_id() else { return };
            if let Some(track) = tracks.iter().find(|track| track.id == current) {
                self.position_ms = track.duration_ms.saturating_sub(1_000);
            }
            self.is_playing = false;
            return;
        }
        if self.queue_index + 1 < self.queue.len() {
            self.queue_index += 1;
        } else if self.repeat == RepeatMode::All {
            self.queue_index = 0;
        } else {
            let Some(current) = self.current_id() else { return };
            if let Some(track) = tracks.iter().find(|track| track.id == current) {
                self.position_ms = track.duration_ms.saturating_sub(1_000);
            }
            self.is_playing = false;
            return;
        }
        if self.queue_index < self.queue.len() {
            self.position_ms = 0;
        }
        self.is_playing = true;
    }

    pub fn previous(&mut self, _tracks: &[Track]) {
        if self.queue.is_empty() {
            return;
        }
        if self.position_ms > 4_000 {
            self.position_ms = 0;
            return;
        }
        if self.shuffle && self.shuffle_history.len() > 1 {
            self.shuffle_history.pop();
            if let Some(index) = self.shuffle_history.last().copied() {
                if (index as usize) < self.queue.len() {
                    self.queue_index = index as usize;
                    self.position_ms = 0;
                    self.is_playing = true;
                    return;
                }
            }
        }
        if self.queue_index > 0 {
            self.queue_index -= 1;
        } else if self.repeat == RepeatMode::All {
            self.queue_index = self.queue.len() - 1;
        }
        self.position_ms = 0;
        self.is_playing = true;
    }

    pub fn seek_fraction(&mut self, fraction: f32, duration_ms: u32) {
        self.position_ms = ((duration_ms as f32) * fraction.clamp(0.0, 1.0)).round() as u32;
    }

    pub fn advance(&mut self, delta_ms: u32, tracks: &[Track]) {
        if !self.is_playing {
            return;
        }
        let Some(current) = self
            .current_id()
            .and_then(|id| tracks.iter().find(|track| track.id == id))
        else {
            return;
        };
        self.position_ms = self.position_ms.saturating_add(delta_ms);
        if self.position_ms >= current.duration_ms {
            self.next(tracks);
        }
    }

    pub fn progress_fraction(&self, duration_ms: u32) -> f32 {
        if duration_ms == 0 {
            0.0
        } else {
            (self.position_ms as f32 / duration_ms as f32).clamp(0.0, 1.0)
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchResults {
    pub playlist_ids: Vec<PlaylistId>,
    pub track_ids: Vec<TrackId>,
}

impl SearchResults {
    pub fn total(&self) -> usize {
        self.playlist_ids.len() + self.track_ids.len()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchFilter {
    All,
    Playlists,
    Tracks,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalSource {
    pub track_id: TrackId,
    pub path: String,
    #[serde(default)]
    pub start_ms: u32,
    /// True when this source is a downloaded copy of an online track.
    #[serde(default)]
    pub cached: bool,
    #[serde(default)]
    pub provider_id: String,
    #[serde(default)]
    pub remote_id: String,
    #[serde(default)]
    pub cover_path: Option<String>,
}

/// Persisted metadata for an online track that is not downloaded yet (for
/// example a track saved into a playlist from online search).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OnlineSource {
    pub track_id: TrackId,
    pub provider_id: String,
    pub remote_id: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IgnoredLocalTrack {
    pub path: String,
    pub start_ms: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalSyncOutcome {
    pub added: usize,
    pub updated: usize,
    pub removed_track_ids: Vec<TrackId>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,
    pub recent_ids: Vec<TrackId>,
    pub settings: Settings,
    pub local_roots: Vec<String>,
    pub local_sources: Vec<LocalSource>,
    pub online_sources: Vec<OnlineSource>,
    /// Local/CUE tracks removed from the library view without deleting files.
    pub ignored_local_tracks: Vec<IgnoredLocalTrack>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    pub library: Library,
    pub playback: PlaybackSession,
    pub route: Route,
    pub selected_playlist: Option<PlaylistId>,
    pub history: Vec<Route>,
    pub forward_history: Vec<Route>,
    history_selection: Vec<Option<PlaylistId>>,
    forward_selection: Vec<Option<PlaylistId>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            library: Library::default(),
            playback: PlaybackSession::default(),
            route: Route::Discover,
            selected_playlist: None,
            history: Vec::new(),
            forward_history: Vec::new(),
            history_selection: Vec::new(),
            forward_selection: Vec::new(),
        }
    }
}

impl AppState {
    pub fn navigate(&mut self, route: Route) {
        if self.route != route {
            self.history.push(self.route);
            self.history_selection.push(self.selected_playlist.clone());
            self.forward_history.clear();
            self.forward_selection.clear();
            self.route = route;
            if self.route != Route::Playlist {
                self.selected_playlist = None;
            }
        }
    }

    /// Close the temporary search route and restore the page that opened it.
    pub fn exit_search(&mut self) {
        if self.route != Route::Search {
            return;
        }
        if let Some(previous) = self.history.pop() {
            self.route = previous;
            self.selected_playlist = self.history_selection.pop().flatten();
            if self.route != Route::Playlist {
                self.selected_playlist = None;
            }
        } else {
            self.route = Route::Discover;
            self.selected_playlist = None;
        }
        self.forward_history.clear();
        self.forward_selection.clear();
    }

    /// While searching, report the page underneath so navigation highlights it.
    pub fn search_origin(&self) -> Option<(Route, Option<PlaylistId>)> {
        if self.route != Route::Search {
            return None;
        }
        let previous = self.history.last().copied().unwrap_or(Route::Discover);
        let playlist = if previous == Route::Playlist {
            self.history_selection.last().cloned().flatten()
        } else {
            None
        };
        Some((previous, playlist))
    }

    /// Open Settings, or leave it when it is already the active route.
    /// Leaving uses normal navigation history so the previous page is restored.
    pub fn toggle_settings(&mut self) {
        if self.route == Route::Settings {
            if self.history.is_empty() {
                self.navigate(Route::Discover);
            } else {
                self.back();
            }
        } else {
            self.navigate(Route::Settings);
        }
    }

    pub fn open_playlist(&mut self, id: PlaylistId) {
        if self.route != Route::Playlist || self.selected_playlist.as_ref() != Some(&id) {
            self.history.push(self.route);
            self.history_selection.push(self.selected_playlist.clone());
            self.forward_history.clear();
            self.forward_selection.clear();
            self.route = Route::Playlist;
            self.selected_playlist = Some(id);
        }
    }

    pub fn back(&mut self) {
        if let Some(previous) = self.history.pop() {
            self.forward_history.push(self.route);
            self.forward_selection.push(self.selected_playlist.clone());
            self.route = previous;
            self.selected_playlist = self.history_selection.pop().flatten();
            if self.route != Route::Playlist {
                self.selected_playlist = None;
            }
        }
    }

    pub fn forward(&mut self) {
        if let Some(next) = self.forward_history.pop() {
            self.history.push(self.route);
            self.history_selection.push(self.selected_playlist.clone());
            self.route = next;
            self.selected_playlist = self.forward_selection.pop().flatten();
            if self.route != Route::Playlist {
                self.selected_playlist = None;
            }
        }
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.playback
            .current_id()
            .and_then(|id| self.library.track(id))
    }

    pub fn playlist(&self, id: &PlaylistId) -> Option<&Playlist> {
        self.library
            .playlists
            .iter()
            .find(|playlist| &playlist.id == id)
    }

    pub fn play_track(&mut self, id: TrackId) -> bool {
        if !self.library.is_track_visible(id) {
            return false;
        }
        if !self.playback.play_track(id, &self.library.tracks) {
            return false;
        }
        self.record_recent(id);
        true
    }

    /// Replace the queue with an explicit list of tracks and start at `start`.
    pub fn play_track_list(&mut self, track_ids: Vec<TrackId>, start: usize) {
        if track_ids.is_empty() {
            return;
        }
        let start = start.min(track_ids.len() - 1);
        self.playback.set_queue(track_ids, start, None);
        if let Some(track_id) = self.playback.current_id() {
            self.record_recent(track_id);
        }
    }

    pub fn play_playlist(&mut self, id: &PlaylistId, start: usize) {
        let Some(playlist) = self.playlist(id).cloned() else {
            return;
        };
        let queue = playlist
            .track_ids
            .into_iter()
            .filter(|track_id| {
                self.library.is_track_visible(*track_id)
                    && self.library.track(*track_id).is_some()
            })
            .collect::<Vec<_>>();
        if queue.is_empty() {
            return;
        }
        let start = start.min(queue.len() - 1);
        self.playback
            .set_queue(queue.clone(), start, Some(id.clone()));
        if let Some(track_id) = queue.get(start).copied() {
            self.record_recent(track_id);
        }
    }

    pub fn toggle_current_playback(&mut self) {
        self.playback.toggle();
        if self.playback.is_playing
            && let Some(id) = self.playback.current_id()
        {
            self.record_recent(id);
        }
    }

    pub fn next_track(&mut self) {
        self.playback.next_manual(&self.library.tracks);
        if let Some(id) = self.playback.current_id() {
            self.record_recent(id);
        }
    }

    pub fn next_track_automatic(&mut self) {
        self.playback.next(&self.library.tracks);
        if let Some(id) = self.playback.current_id() {
            self.record_recent(id);
        }
    }

    pub fn previous_track(&mut self) {
        self.playback.previous(&self.library.tracks);
        if let Some(id) = self.playback.current_id() {
            self.record_recent(id);
        }
    }

    pub fn toggle_like(&mut self, id: TrackId) {
        if let Some(track) = self.library.tracks.iter_mut().find(|track| track.id == id) {
            track.liked = !track.liked;
        }
    }

    pub fn set_shuffle(&mut self, enabled: bool) {
        self.playback.set_shuffle(enabled);
    }

    pub fn cycle_playback_mode(&mut self) {
        match (self.playback.repeat, self.playback.shuffle) {
            (RepeatMode::Off, _) => {
                self.playback.repeat = RepeatMode::All;
            }
            (RepeatMode::All, false) => {
                self.playback.set_shuffle(true);
            }
            (RepeatMode::All, true) => {
                self.playback.set_shuffle(false);
                self.playback.repeat = RepeatMode::One;
            }
            (RepeatMode::One, _) => {
                self.playback.set_shuffle(false);
                self.playback.repeat = RepeatMode::Off;
            }
        }
    }

    pub fn tick(&mut self, delta_ms: u32) {
        let before = self.playback.current_id();
        self.playback.advance(delta_ms, &self.library.tracks);
        let after = self.playback.current_id();
        if before != after
            && let Some(id) = after
        {
            self.record_recent(id);
        }
    }

    pub fn sync_local_tracks(
        &mut self,
        incoming: Vec<(String, Track)>,
        roots: Vec<String>,
    ) -> LocalSyncOutcome {
        self.sync_local_tracks_preserving(incoming, roots, &[])
    }

    pub fn sync_local_tracks_preserving(
        &mut self,
        incoming: Vec<(String, Track)>,
        roots: Vec<String>,
        preserve_paths: &[String],
    ) -> LocalSyncOutcome {
        let outcome = self
            .library
            .sync_local_tracks_preserving(incoming, roots, preserve_paths);
        if !outcome.removed_track_ids.is_empty() {
            let removed: HashSet<TrackId> = outcome.removed_track_ids.iter().copied().collect();
            let old_current = self.playback.current_id();
            let old_index = self.playback.queue_index;
            let old_queue = std::mem::take(&mut self.playback.queue);
            let mut new_index = None;
            for (index, id) in old_queue.into_iter().enumerate() {
                if removed.contains(&id) {
                    continue;
                }
                if index == old_index {
                    new_index = Some(self.playback.queue.len());
                }
                self.playback.queue.push(id);
            }
            if self.playback.queue.is_empty() {
                self.playback.queue_index = 0;
                self.playback.position_ms = 0;
                self.playback.is_playing = false;
                self.playback.context_playlist = None;
            } else if let Some(index) = new_index {
                self.playback.queue_index = index;
                if self.playback.current_id() != old_current {
                    self.playback.position_ms = 0;
                }
            } else {
                self.playback.queue_index = old_index.min(self.playback.queue.len() - 1);
                self.playback.position_ms = 0;
            }
            self.playback.shuffle_history.clear();
            if self.playback.shuffle {
                self.playback.seed_shuffle();
            }
        }
        if self.library.has_local_sources() {
            let old_current = self.playback.current_id();
            let old_index = self.playback.queue_index;
            let old_queue = std::mem::take(&mut self.playback.queue);
            let old_len = old_queue.len();
            let mut new_index = None;
            for (index, id) in old_queue.into_iter().enumerate() {
                if !self.library.is_track_visible(id) || self.library.track(id).is_none() {
                    continue;
                }
                if index == old_index {
                    new_index = Some(self.playback.queue.len());
                }
                self.playback.queue.push(id);
            }
            if self.playback.queue.is_empty() {
                self.playback.queue_index = 0;
                self.playback.position_ms = 0;
                self.playback.is_playing = false;
                self.playback.context_playlist = None;
            } else if let Some(index) = new_index {
                self.playback.queue_index = index;
            } else {
                self.playback.queue_index = old_index.min(self.playback.queue.len() - 1);
                self.playback.position_ms = 0;
                if self.playback.current_id() != old_current {
                    self.playback.is_playing = false;
                }
            }
            if self
                .playback
                .context_playlist
                .as_ref()
                .and_then(|id| self.library.playlists.iter().find(|playlist| &playlist.id == id))
                .is_some_and(|playlist| !self.library.is_playlist_visible(playlist))
            {
                self.playback.context_playlist = None;
            }
            if self.playback.queue.len() != old_len || self.playback.current_id() != old_current {
                self.playback.shuffle_history.clear();
                if self.playback.shuffle && !self.playback.queue.is_empty() {
                    self.playback.seed_shuffle();
                }
            }
        }
        outcome
    }

    fn remove_tracks_and_references(&mut self, removed: &HashSet<TrackId>) {
        if removed.is_empty() {
            return;
        }
        let old_current = self.playback.current_id();
        let current_removed = old_current.is_some_and(|id| removed.contains(&id));
        self.library
            .local_sources
            .retain(|source| !removed.contains(&source.track_id));
        self.library.tracks.retain(|track| !removed.contains(&track.id));
        for playlist in &mut self.library.playlists {
            playlist.track_ids.retain(|id| !removed.contains(id));
        }
        self.library.recent_ids.retain(|id| !removed.contains(id));

        let old_index = self.playback.queue_index;
        let old_queue = std::mem::take(&mut self.playback.queue);
        let mut new_index = None;
        for (index, id) in old_queue.into_iter().enumerate() {
            if removed.contains(&id) {
                continue;
            }
            if index == old_index {
                new_index = Some(self.playback.queue.len());
            }
            self.playback.queue.push(id);
        }
        if self.playback.queue.is_empty() {
            self.playback.queue_index = 0;
            self.playback.position_ms = 0;
            self.playback.is_playing = false;
            self.playback.context_playlist = None;
        } else if let Some(index) = new_index {
            self.playback.queue_index = index;
            if current_removed {
                self.playback.position_ms = 0;
            }
        } else {
            self.playback.queue_index = old_index.min(self.playback.queue.len() - 1);
            self.playback.position_ms = 0;
        }
        if current_removed {
            self.playback.is_playing = false;
        }
        self.playback.shuffle_history.clear();
        if self.playback.shuffle && !self.playback.queue.is_empty() {
            self.playback.seed_shuffle();
        }
    }

    /// Remove cached online sources whose files no longer exist, together with
    /// their tracks, playlist/recent references and playback queue entries.
    pub fn purge_missing_cached_sources(&mut self) -> Vec<TrackId> {
        let removed: HashSet<TrackId> = self
            .library
            .local_sources
            .iter()
            .filter(|source| source.cached && !std::path::Path::new(&source.path).is_file())
            .map(|source| source.track_id)
            .collect();
        self.remove_tracks_and_references(&removed);
        let mut ids: Vec<TrackId> = removed.into_iter().collect();
        ids.sort_by_key(|id| id.0);
        ids
    }

    /// Remove tracks from the library without touching local files on disk.
    pub fn remove_library_tracks(&mut self, ids: &[TrackId]) -> Vec<TrackId> {
        let removed: HashSet<TrackId> = ids
            .iter()
            .copied()
            .filter(|id| self.library.track(*id).is_some())
            .collect();
        if removed.is_empty() {
            return Vec::new();
        }
        let mut removed_ids: Vec<TrackId> = removed.iter().copied().collect();
        removed_ids.sort_by_key(|id| id.0);
        self.remove_tracks_and_references(&removed);
        removed_ids
    }

    /// Remove a local source entry and its track/references after the file was
    /// deleted from disk.
    pub fn remove_local_source(&mut self, track_id: TrackId) -> bool {
        let exists = self
            .library
            .local_sources
            .iter()
            .any(|source| source.track_id == track_id);
        if !exists {
            return false;
        }
        let removed: HashSet<TrackId> = std::iter::once(track_id).collect();
        self.remove_tracks_and_references(&removed);
        true
    }

    /// Delete a playlist without touching its tracks or local files.
    pub fn delete_playlist(&mut self, id: &PlaylistId) -> bool {
        let Some(index) = self.library.playlists.iter().position(|p| &p.id == id) else {
            return false;
        };
        self.library.playlists.remove(index);
        if self.selected_playlist.as_ref() == Some(id) {
            self.selected_playlist = None;
        }
        if self.playback.context_playlist.as_ref() == Some(id) {
            self.playback.context_playlist = None;
        }
        true
    }

    pub fn current_source_path(&self) -> Option<&str> {
        self.playback
            .current_id()
            .and_then(|id| self.library.source_path(id))
    }

    pub fn create_playlist(
        &mut self,
        name: impl Into<String>,
        description: impl Into<String>,
        track_ids: Vec<TrackId>,
    ) -> PlaylistId {
        let name = name.into().trim().to_string();
        let description = description.into().trim().to_string();
        let mut sequence = self.library.playlists.len() + 1;
        let id = loop {
            let candidate = PlaylistId(format!("user-{sequence}"));
            if self.playlist(&candidate).is_none() {
                break candidate;
            }
            sequence += 1;
        };
        let playlist = Playlist {
            id: id.clone(),
            name,
            description,
            curator: String::new(),
            track_ids,
            tags: Vec::new(),
            updated_days_ago: 0,
            kind: PlaylistKind::User,
        };
        self.library.playlists.insert(0, playlist);
        id
    }

    pub fn add_track_to_playlist(&mut self, playlist_id: &PlaylistId, track_id: TrackId) -> bool {
        let Some(playlist) = self
            .library
            .playlists
            .iter_mut()
            .find(|playlist| &playlist.id == playlist_id)
        else {
            return false;
        };
        if playlist.track_ids.contains(&track_id) {
            return false;
        }
        playlist.track_ids.push(track_id);
        playlist.updated_days_ago = 0;
        true
    }

    pub fn remove_track_from_playlist(
        &mut self,
        playlist_id: &PlaylistId,
        track_id: TrackId,
    ) -> bool {
        self.remove_tracks_from_playlist(playlist_id, &[track_id]) > 0
    }

    pub fn remove_tracks_from_playlist(
        &mut self,
        playlist_id: &PlaylistId,
        track_ids: &[TrackId],
    ) -> usize {
        let Some(playlist) = self
            .library
            .playlists
            .iter_mut()
            .find(|playlist| &playlist.id == playlist_id)
        else {
            return 0;
        };
        let before = playlist.track_ids.len();
        playlist
            .track_ids
            .retain(|track_id| !track_ids.contains(track_id));
        let removed = before - playlist.track_ids.len();
        if removed > 0 {
            playlist.updated_days_ago = 0;
        }
        removed
    }

    /// Move a playlist entry within the playlist. Indexes are clamped; moving a
    /// track onto itself or an empty playlist is a no-op.
    pub fn move_track_in_playlist(
        &mut self,
        playlist_id: &PlaylistId,
        from: usize,
        to: usize,
    ) -> bool {
        let Some(playlist) = self
            .library
            .playlists
            .iter_mut()
            .find(|playlist| &playlist.id == playlist_id)
        else {
            return false;
        };
        if playlist.track_ids.is_empty() {
            return false;
        }
        let from = from.min(playlist.track_ids.len() - 1);
        let to = to.min(playlist.track_ids.len() - 1);
        if from == to {
            return false;
        }
        let track_id = playlist.track_ids.remove(from);
        playlist.track_ids.insert(to, track_id);
        playlist.updated_days_ago = 0;
        true
    }

    pub fn search(&self, query: &str, filter: SearchFilter) -> SearchResults {
        let needle = query.trim().to_lowercase();
        let tokens: Vec<&str> = needle.split_whitespace().filter(|s| !s.is_empty()).collect();
        let matches = |haystack: &str| {
            if tokens.is_empty() {
                return true;
            }
            let haystack = haystack.to_lowercase();
            tokens.iter().all(|token| haystack.contains(token))
        };

        let playlist_ids = if filter == SearchFilter::Tracks {
            Vec::new()
        } else {
            self.library
                .playlists
                .iter()
                .filter(|playlist| self.library.is_playlist_visible(playlist))
                .filter(|playlist| {
                    let related_tracks = playlist
                        .track_ids
                        .iter()
                        .filter_map(|id| self.library.track(*id))
                        .map(|track| {
                            format!(
                                "{} {} {} {}",
                                track.title, track.artist, track.album, track.genre
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    let text = format!(
                        "{} {} {} {} {}",
                        playlist.name,
                        playlist.description,
                        playlist.curator,
                        playlist.tags.join(" "),
                        related_tracks
                    );
                    matches(&text)
                })
                .map(|playlist| playlist.id.clone())
                .collect()
        };

        let track_ids = if filter == SearchFilter::Playlists {
            Vec::new()
        } else {
            self.library
                .tracks
                .iter()
                .filter(|track| self.library.is_track_visible(track.id))
                .filter(|track| {
                    let text = format!(
                        "{} {} {} {}",
                        track.title, track.artist, track.album, track.genre
                    );
                    matches(&text)
                })
                .map(|track| track.id)
                .collect()
        };

        SearchResults {
            playlist_ids,
            track_ids,
        }
    }

    pub fn favorites(&self) -> Vec<&Track> {
        self.library
            .tracks
            .iter()
            .filter(|track| track.liked && self.library.is_track_visible(track.id))
            .collect()
    }

    pub fn recent_tracks(&self) -> Vec<&Track> {
        self.library
            .recent_ids
            .iter()
            .filter_map(|id| self.library.track(*id))
            .filter(|track| self.library.is_track_visible(track.id))
            .collect()
    }

    fn record_recent(&mut self, id: TrackId) {
        self.library.recent_ids.retain(|existing| *existing != id);
        self.library.recent_ids.insert(0, id);
        self.library.recent_ids.truncate(40);
    }
}

impl Library {
    pub fn track(&self, id: TrackId) -> Option<&Track> {
        self.tracks.iter().find(|track| track.id == id)
    }

    pub fn source_path(&self, id: TrackId) -> Option<&str> {
        self.local_sources
            .iter()
            .find(|source| source.track_id == id)
            .map(|source| source.path.as_str())
    }

    pub fn cached_online_source(&self, provider_id: &str, remote_id: &str) -> Option<&LocalSource> {
        self.local_sources.iter().find(|source| {
            source.cached && source.provider_id == provider_id && source.remote_id == remote_id
        })
    }

    pub fn source_cover_path(&self, id: TrackId) -> Option<&str> {
        self.local_sources
            .iter()
            .find(|source| source.track_id == id)
            .and_then(|source| source.cover_path.as_deref())
    }

    pub fn has_local_sources(&self) -> bool {
        !self.local_sources.is_empty()
    }

    pub fn is_local_source_track(&self, id: TrackId) -> bool {
        self.local_sources.iter().any(|source| source.track_id == id)
    }

    pub fn ignore_local_track(&mut self, path: &str, start_ms: u32) {
        let path = path.trim();
        if path.is_empty() {
            return;
        }
        if !self.is_ignored_local_track(path, start_ms) {
            self.ignored_local_tracks.push(IgnoredLocalTrack {
                path: path.to_owned(),
                start_ms,
            });
        }
    }

    pub fn is_ignored_local_track(&self, path: &str, start_ms: u32) -> bool {
        let path = path.strip_prefix("\\\\?\\").unwrap_or(path);
        self.ignored_local_tracks.iter().any(|ignored| {
            let ignored_path = ignored
                .path
                .strip_prefix("\\\\?\\")
                .unwrap_or(&ignored.path);
            ignored.start_ms == start_ms && ignored_path.eq_ignore_ascii_case(path)
        })
    }

    /// Tracks that can actually be played: local files with a synced source and
    /// online tracks (which are `local == false`). Unlinked local rows are
    /// hidden so stale persisted data never appears as playable content.
    pub fn visible_tracks(&self) -> Vec<&Track> {
        self.tracks
            .iter()
            .filter(|track| self.is_track_visible(track.id))
            .collect()
    }

    pub fn is_track_visible(&self, id: TrackId) -> bool {
        self.track(id)
            .is_some_and(|track| !track.local || self.is_local_source_track(id))
    }

    pub fn is_playlist_visible(&self, _playlist: &Playlist) -> bool {
        true
    }

    pub fn visible_playlists(&self) -> Vec<&Playlist> {
        self.playlists
            .iter()
            .filter(|playlist| self.is_playlist_visible(playlist))
            .collect()
    }

    pub fn sync_local_tracks(
        &mut self,
        incoming: Vec<(String, Track)>,
        roots: Vec<String>,
    ) -> LocalSyncOutcome {
        self.sync_local_tracks_preserving(incoming, roots, &[])
    }

    /// Merge a scan result while preserving existing local rows that were in
    /// the failed scope of a partial scan (offline drive, permission error or
    /// unreadable file). This prevents temporary I/O failures from deleting
    /// playlist membership and likes.
    pub fn sync_local_tracks_preserving(
        &mut self,
        incoming: Vec<(String, Track)>,
        roots: Vec<String>,
        preserve_paths: &[String],
    ) -> LocalSyncOutcome {
        let old_sources = std::mem::take(&mut self.local_sources);
        let old_ids: HashSet<TrackId> = old_sources.iter().map(|source| source.track_id).collect();
        let old_tracks: HashMap<TrackId, Track> = self
            .tracks
            .iter()
            .filter(|track| old_ids.contains(&track.id))
            .map(|track| (track.id, track.clone()))
            .collect();
        let mut existing: HashMap<(String, u32), (TrackId, bool, u16)> = HashMap::new();
        for source in &old_sources {
            if source.cached {
                continue;
            }
            if let Some(track) = self.tracks.iter().find(|track| track.id == source.track_id) {
                existing.insert(
                    (source.path.clone(), source.start_ms),
                    (track.id, track.liked, track.added_days_ago),
                );
            }
        }

        self.tracks.retain(|track| !old_ids.contains(&track.id));
        let mut used_ids: HashSet<TrackId> = self
            .tracks
            .iter()
            .map(|track| track.id)
            .chain(old_ids.iter().copied())
            .collect();
        let mut new_sources = Vec::new();
        let mut new_tracks = Vec::new();
        let mut seen_sources = HashSet::new();
        let mut added = 0;
        let mut updated = 0;

        for (raw_path, mut track) in incoming {
            let path = raw_path.trim().to_string();
            let start_ms = track.source_start_ms;
            if self.is_ignored_local_track(&path, start_ms) {
                continue;
            }
            let key = (path.clone(), start_ms);
            if path.is_empty() || !seen_sources.insert(key.clone()) {
                continue;
            }
            let existing_entry = existing.remove(&key);
            let (id, is_existing) = match existing_entry {
                Some((id, liked, added_days_ago)) => {
                    track.liked = liked;
                    track.added_days_ago = added_days_ago;
                    (id, true)
                }
                None => {
                    let mut candidate = stable_local_track_id(&path, start_ms);
                    while candidate.0 == 0 || used_ids.contains(&candidate) {
                        candidate.0 = candidate.0.wrapping_add(1);
                        if candidate.0 == 0 {
                            candidate.0 = 1;
                        }
                    }
                    (candidate, false)
                }
            };
            used_ids.insert(id);
            track.id = id;
            track.local = true;
            if is_existing {
                updated += 1;
            } else {
                added += 1;
            }
            new_sources.push(LocalSource {
                track_id: id,
                path: path.clone(),
                start_ms,
                cached: false,
                provider_id: String::new(),
                remote_id: String::new(),
                cover_path: None,
            });
            new_tracks.push(track);
        }

        if !preserve_paths.is_empty() {
            for source in &old_sources {
                if !source.cached
                    && existing.contains_key(&(source.path.clone(), source.start_ms))
                    && preserve_paths
                    .iter()
                    .any(|failed| path_in_failed_scope(&source.path, failed))
                    && let Some(track) = old_tracks.get(&source.track_id).cloned()
                {
                    new_sources.push(LocalSource {
                        track_id: source.track_id,
                        path: source.path.clone(),
                        start_ms: source.start_ms,
                        cached: false,
                        provider_id: String::new(),
                        remote_id: String::new(),
                        cover_path: None,
                    });
                    new_tracks.push(track);
                }
            }
        }

        // Downloaded online audio lives outside the scanned roots. Keep those
        // cached sources even when a scan refreshes or removes every local root.
        for source in &old_sources {
            if !source.cached || source.path.trim().is_empty() {
                continue;
            }
            let key = (source.path.clone(), source.start_ms);
            if seen_sources.insert(key)
                && let Some(track) = old_tracks.get(&source.track_id).cloned()
            {
                new_sources.push(source.clone());
                new_tracks.push(track);
            }
        }

        let new_ids: HashSet<TrackId> = new_sources.iter().map(|source| source.track_id).collect();
        let removed_track_ids: Vec<TrackId> = old_ids
            .iter()
            .copied()
            .filter(|id| !new_ids.contains(id))
            .collect();
        if !removed_track_ids.is_empty() {
            let removed: HashSet<TrackId> = removed_track_ids.iter().copied().collect();
            for playlist in &mut self.playlists {
                playlist.track_ids.retain(|id| !removed.contains(id));
            }
            self.recent_ids.retain(|id| !removed.contains(id));
        }

        self.tracks.extend(new_tracks);
        self.local_sources = new_sources;
        self.local_roots = normalize_local_roots(roots);

        LocalSyncOutcome {
            added,
            updated,
            removed_track_ids,
        }
    }

}

fn normalize_local_roots(roots: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut normalized = Vec::new();
    for root in roots {
        let trimmed = root.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut owned = trimmed.to_string();
        while owned.len() > 3 && (owned.ends_with('/') || owned.ends_with('\\')) {
            owned.pop();
        }
        if seen.insert(owned.clone()) {
            normalized.push(owned);
        }
    }
    normalized
}

fn path_in_failed_scope(path: &str, failed: &str) -> bool {
    let normalize = |value: &str| {
        value
            .trim()
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_lowercase()
    };
    let path = normalize(path);
    let failed = normalize(failed);
    if path.is_empty() || failed.is_empty() {
        return false;
    }
    path == failed
        || path
            .strip_prefix(&failed)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn stable_local_track_id(path: &str, start_ms: u32) -> TrackId {
    let mut hash = 2_166_136_261u32;
    for byte in path.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    for byte in start_ms.to_le_bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    TrackId(0x8000_0000 | (hash & 0x7fff_ffff))
}

#[cfg(test)]
fn playlist_id(value: &str) -> PlaylistId {
    PlaylistId(value.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_track(
        id: u32,
        title: &str,
        artist: &str,
        album: &str,
        duration_ms: u32,
    ) -> Track {
        Track {
            id: TrackId(id),
            title: title.to_owned(),
            artist: artist.to_owned(),
            album: album.to_owned(),
            duration_ms,
            ..Track::default()
        }
    }

    fn test_tracks() -> Vec<Track> {
        vec![
            sample_track(1, "夜行公路", "KIRA", "After Dark", 222_000),
            sample_track(2, "Aurora Night", "LUNE", "After the Aurora", 246_000),
            sample_track(3, "夜航星", "陈逾", "潮湿的房间", 238_000),
            sample_track(4, "Midnight Bloom", "MIRA VALE", "Amber Hotel", 228_000),
        ]
    }

    fn test_state() -> AppState {
        let mut state = AppState::default();
        state.library.tracks = test_tracks();
        state.library.tracks[0].liked = true;
        state.library.tracks[1].liked = true;
        state.library.playlists = vec![
            Playlist {
                id: playlist_id("mix-night"),
                name: "深夜漫游".to_owned(),
                description: "夜晚歌单".to_owned(),
                curator: "You".to_owned(),
                track_ids: vec![TrackId(1), TrackId(2), TrackId(3)],
                tags: vec!["夜间".to_owned()],
                kind: PlaylistKind::User,
                ..Playlist::default()
            },
            Playlist {
                id: playlist_id("mix-drive"),
                name: "Night Drive".to_owned(),
                description: "English playlist".to_owned(),
                curator: "You".to_owned(),
                track_ids: vec![TrackId(2), TrackId(4)],
                tags: vec!["night".to_owned()],
                kind: PlaylistKind::User,
                ..Playlist::default()
            },
        ];
        state.library.recent_ids = vec![TrackId(2), TrackId(1), TrackId(3)];
        state
    }

    fn local_track(title: &str, duration_ms: u32) -> Track {
        Track {
            title: title.to_owned(),
            artist: "Local Artist".to_owned(),
            album: "Local Album".to_owned(),
            duration_ms,
            format: AudioFormat::Flac,
            bit_depth: Some(24),
            sample_rate_khz: Some(96),
            local: true,
            ..Track::default()
        }
    }

    #[test]
    fn default_state_starts_empty_and_paused() {
        let state = AppState::default();
        assert!(state.library.tracks.is_empty());
        assert!(state.library.playlists.is_empty());
        assert!(state.current_track().is_none());
        assert!(!state.playback.is_playing);
        assert_eq!(state.playback.position_ms, 0);
    }

    #[test]
    fn visibility_hides_unlinked_local_rows_and_keeps_online_tracks() {
        let mut state = AppState::default();
        state.library.tracks.push(Track {
            id: TrackId(1),
            title: "Unlinked local".to_owned(),
            local: true,
            ..Track::default()
        });
        state.library.tracks.push(Track {
            id: TrackId(2),
            title: "Online track".to_owned(),
            local: false,
            ..Track::default()
        });
        assert_eq!(state.library.visible_tracks().len(), 1);
        assert!(!state.library.is_track_visible(TrackId(1)));
        assert!(state.library.is_track_visible(TrackId(2)));
        assert!(!state.play_track(TrackId(1)));
        assert!(state.play_track(TrackId(2)));
        assert_eq!(state.current_track().map(|track| track.id), Some(TrackId(2)));
    }

    #[test]
    fn queue_advances_and_respects_repeat_one() {
        let mut playback = PlaybackSession::default();
        let tracks = vec![
            sample_track(1, "One", "A", "B", 1_000),
            sample_track(2, "Two", "A", "B", 2_000),
        ];
        playback.set_queue(vec![TrackId(1), TrackId(2)], 0, None);
        playback.advance(1_000, &tracks);
        assert_eq!(playback.current_id(), Some(TrackId(2)));
        playback.repeat = RepeatMode::One;
        playback.advance(2_000, &tracks);
        assert_eq!(playback.current_id(), Some(TrackId(2)));
        assert_eq!(playback.position_ms, 0);
    }

    #[test]
    fn manual_next_advances_even_in_repeat_one() {
        let mut playback = PlaybackSession::default();
        let tracks = vec![
            sample_track(1, "One", "A", "B", 1_000),
            sample_track(2, "Two", "A", "B", 2_000),
        ];
        playback.set_queue(vec![TrackId(1), TrackId(2)], 0, None);
        playback.repeat = RepeatMode::One;
        playback.next_manual(&tracks);
        assert_eq!(playback.current_id(), Some(TrackId(2)));
        assert!(playback.is_playing);
    }

    #[test]
    fn shuffle_visits_each_track_once_per_cycle_and_previous_restores_history() {
        let mut playback = PlaybackSession::default();
        let tracks = test_tracks();
        playback.set_queue(vec![TrackId(1), TrackId(2), TrackId(3), TrackId(4)], 0, None);
        playback.set_shuffle(true);
        let first = playback.current_id().expect("current track");
        let mut visited = vec![first];
        for _ in 0..3 {
            playback.next_manual(&tracks);
            visited.push(playback.current_id().expect("current track"));
        }
        let mut unique = visited.clone();
        unique.sort_by_key(|id| id.0);
        unique.dedup();
        assert_eq!(unique.len(), 4, "shuffle repeated before covering the queue: {visited:?}");

        let before_previous = playback.current_id();
        playback.previous(&tracks);
        assert_ne!(playback.current_id(), before_previous);
    }

    #[test]
    fn search_matches_tracks_and_playlists_in_both_languages() {
        let state = test_state();
        let chinese = state.search("夜", SearchFilter::All);
        assert!(chinese.track_ids.contains(&TrackId(1)));
        assert!(chinese.track_ids.contains(&TrackId(3)));
        assert!(chinese.playlist_ids.contains(&playlist_id("mix-night")));

        let english = state.search("night", SearchFilter::All);
        assert!(english.track_ids.contains(&TrackId(2)));
        assert!(english.playlist_ids.contains(&playlist_id("mix-drive")));

        let playlists = state.search("夜", SearchFilter::Playlists);
        assert!(playlists.track_ids.is_empty());
        let tracks = state.search("夜", SearchFilter::Tracks);
        assert!(tracks.playlist_ids.is_empty());
    }

    #[test]
    fn invalid_track_ids_do_not_start_first_track_or_pollute_recent() {
        let mut state = test_state();
        let before = state.playback.current_id();
        assert!(!state.play_track(TrackId(999)));
        assert_eq!(state.playback.current_id(), before);
        assert!(!state.library.recent_ids.contains(&TrackId(999)));
    }

    #[test]
    fn creating_a_playlist_preserves_selection_order() {
        let mut state = test_state();
        let before = state.library.playlists.len();
        let id = state.create_playlist(
            "  新歌单  ",
            " 测试描述 ",
            vec![TrackId(3), TrackId(1), TrackId(2)],
        );
        assert_eq!(state.library.playlists.len(), before + 1);
        let playlist = state.playlist(&id).unwrap();
        assert_eq!(playlist.name, "新歌单");
        assert_eq!(playlist.description, "测试描述");
        assert_eq!(playlist.track_ids, vec![TrackId(3), TrackId(1), TrackId(2)]);
    }

    #[test]
    fn liking_and_recent_are_stateful() {
        let mut state = test_state();
        assert!(state.library.track(TrackId(1)).unwrap().liked);
        state.toggle_like(TrackId(1));
        assert!(!state.library.track(TrackId(1)).unwrap().liked);
        assert!(state.play_track(TrackId(4)));
        assert_eq!(state.library.recent_ids[0], TrackId(4));
        assert_eq!(
            state
                .library
                .recent_ids
                .iter()
                .filter(|id| **id == TrackId(4))
                .count(),
            1
        );
    }

    #[test]
    fn playing_on_the_recent_page_updates_history_for_the_next_reload() {
        let mut state = test_state();
        assert_eq!(
            state.library.recent_ids,
            vec![TrackId(2), TrackId(1), TrackId(3)]
        );

        state.navigate(Route::Recent);
        assert!(state.play_track(TrackId(3)));
        assert_eq!(
            state.library.recent_ids,
            vec![TrackId(3), TrackId(2), TrackId(1)]
        );
        assert_eq!(state.playback.current_id(), Some(TrackId(3)));

        state.toggle_current_playback();
        assert_eq!(state.library.recent_ids[0], TrackId(3));
        state.toggle_current_playback();
        assert_eq!(state.library.recent_ids[0], TrackId(3));
        state.next_track();
        assert_eq!(
            Some(state.library.recent_ids[0]),
            state.playback.current_id()
        );
        state.next_track_automatic();
        assert_eq!(
            Some(state.library.recent_ids[0]),
            state.playback.current_id()
        );
        state.previous_track();
        assert_eq!(
            Some(state.library.recent_ids[0]),
            state.playback.current_id()
        );
    }

    #[test]
    fn playing_outside_recent_still_moves_the_track_to_the_front() {
        let mut state = test_state();
        state.navigate(Route::Library);
        assert!(state.play_track(TrackId(3)));
        assert_eq!(
            state.library.recent_ids,
            vec![TrackId(3), TrackId(2), TrackId(1)]
        );
    }

    #[test]
    fn remove_library_tracks_cleans_references_without_touching_files() {
        let mut state = test_state();
        let playlist_id = playlist_id("mix-remove-test");
        state.library.playlists.push(Playlist {
            id: playlist_id.clone(),
            name: "Mix".to_owned(),
            track_ids: vec![TrackId(1), TrackId(2)],
            ..Playlist::default()
        });
        state.library.recent_ids = vec![TrackId(1), TrackId(2)];
        let removed = state.remove_library_tracks(&[TrackId(1), TrackId(99)]);
        assert_eq!(removed, vec![TrackId(1)]);
        assert!(state.library.track(TrackId(1)).is_none());
        assert!(state.library.track(TrackId(2)).is_some());
        assert_eq!(
            state.playlist(&playlist_id).unwrap().track_ids,
            vec![TrackId(2)]
        );
        assert_eq!(state.library.recent_ids, vec![TrackId(2)]);
    }

    #[test]
    fn playback_mode_cycle_combines_shuffle_and_repeat() {
        let mut state = test_state();
        state.cycle_playback_mode();
        assert_eq!(state.playback.repeat, RepeatMode::All);
        assert!(!state.playback.shuffle);

        state.cycle_playback_mode();
        assert_eq!(state.playback.repeat, RepeatMode::All);
        assert!(state.playback.shuffle);

        state.cycle_playback_mode();
        assert_eq!(state.playback.repeat, RepeatMode::One);
        assert!(!state.playback.shuffle);

        state.cycle_playback_mode();
        assert_eq!(state.playback.repeat, RepeatMode::Off);
        assert!(!state.playback.shuffle);
    }

    #[test]
    fn exiting_search_restores_origin_route_and_playlist() {
        let mut state = test_state();
        state.navigate(Route::Library);
        state.open_playlist(playlist_id("mix-drive"));
        state.navigate(Route::Search);
        let origin = state.search_origin().expect("search keeps origin");
        assert_eq!(origin.0, Route::Playlist);
        assert_eq!(origin.1, Some(playlist_id("mix-drive")));
        state.exit_search();
        assert_eq!(state.route, Route::Playlist);
        assert_eq!(state.selected_playlist, Some(playlist_id("mix-drive")));
        assert!(state.search_origin().is_none());
        assert!(state.forward_history.is_empty());
    }

    #[test]
    fn navigation_history_is_reversible() {
        let mut state = test_state();
        state.navigate(Route::Library);
        state.open_playlist(playlist_id("mix-drive"));
        assert_eq!(state.route, Route::Playlist);
        state.back();
        assert_eq!(state.route, Route::Library);
        state.forward();
        assert_eq!(state.route, Route::Playlist);
        assert_eq!(state.selected_playlist, Some(playlist_id("mix-drive")));
    }

    #[test]
    fn toggling_settings_opens_and_closes_back_to_previous_route() {
        let mut state = test_state();
        state.route = Route::Library;
        state.toggle_settings();
        assert_eq!(state.route, Route::Settings);
        assert_eq!(state.history.last(), Some(&Route::Library));

        state.toggle_settings();
        assert_eq!(state.route, Route::Library);
        assert!(state.history.is_empty());
    }

    #[test]
    fn closing_settings_without_history_returns_to_discover() {
        let mut state = test_state();
        state.route = Route::Settings;
        state.toggle_settings();
        assert_eq!(state.route, Route::Discover);
    }

    #[test]
    fn lyrics_pick_latest_started_line() {
        let track = Track {
            lyrics: vec![
                LyricLine {
                    at_ms: 0,
                    original: "Line one".to_owned(),
                    translation: None,
                },
                LyricLine {
                    at_ms: 17_000,
                    original: "Line two".to_owned(),
                    translation: None,
                },
                LyricLine {
                    at_ms: 34_000,
                    original: "Line three".to_owned(),
                    translation: None,
                },
            ],
            ..Track::default()
        };
        assert_eq!(track.active_lyric_index(0), 0);
        assert_eq!(track.active_lyric_index(17_000), 1);
        assert_eq!(track.active_lyric_index(35_000), 2);
        assert_eq!(track.active_lyric_index(999_000), 2);
    }

    #[test]
    fn local_sync_preserves_ids_likes_and_removes_deleted_tracks() {
        let mut library = Library::default();
        let first = local_track("First", 120_000);
        let second = local_track("Second", 180_000);
        let outcome = library.sync_local_tracks(
            vec![
                ("C:/Music/a.flac".to_owned(), first),
                ("C:/Music/b.flac".to_owned(), second),
            ],
            vec![" C:/Music ".to_owned(), "C:/Music/".to_owned()],
        );
        assert_eq!(outcome.added, 2);
        assert_eq!(outcome.updated, 0);
        assert_eq!(library.local_sources.len(), 2);
        assert_eq!(library.local_roots, vec!["C:/Music".to_owned()]);
        assert_eq!(library.tracks.len(), 2);

        let first_id = library
            .local_sources
            .iter()
            .find(|source| source.path == "C:/Music/a.flac")
            .map(|source| source.track_id)
            .unwrap();
        library
            .tracks
            .iter_mut()
            .find(|track| track.id == first_id)
            .unwrap()
            .liked = true;
        let second_id = library
            .local_sources
            .iter()
            .find(|source| source.path == "C:/Music/b.flac")
            .map(|source| source.track_id)
            .unwrap();
        assert_ne!(first_id, second_id);

        let outcome = library.sync_local_tracks(
            vec![("C:/Music/a.flac".to_owned(), local_track("First Renamed", 121_000))],
            vec!["C:/Music".to_owned()],
        );
        assert_eq!(outcome.added, 0);
        assert_eq!(outcome.updated, 1);
        assert_eq!(outcome.removed_track_ids, vec![second_id]);
        assert_eq!(library.source_path(first_id), Some("C:/Music/a.flac"));
        let kept = library.track(first_id).unwrap();
        assert_eq!(kept.title, "First Renamed");
        assert!(kept.liked);
        assert!(library.track(second_id).is_none());
        assert_eq!(library.tracks.len(), 1);
    }

    #[test]
    fn partial_scan_preserves_sources_in_failed_scope() {
        let mut library = Library::default();
        library.sync_local_tracks(
            vec![
                ("C:/Music/a.flac".to_owned(), local_track("A", 90_000)),
                ("C:/Music/b.flac".to_owned(), local_track("B", 90_000)),
            ],
            vec!["C:/Music".to_owned()],
        );
        let b = library
            .local_sources
            .iter()
            .find(|source| source.path == "C:/Music/b.flac")
            .map(|source| source.track_id)
            .expect("b source");

        let outcome = library.sync_local_tracks_preserving(
            vec![("C:/Music/a.flac".to_owned(), local_track("A", 90_000))],
            vec!["C:/Music".to_owned()],
            &["C:/Music".to_owned()],
        );
        assert!(outcome.removed_track_ids.is_empty());
        assert_eq!(library.source_path(b), Some("C:/Music/b.flac"));
        assert!(library.track(b).is_some());
    }

    #[test]
    fn replacing_local_roots_removes_previous_tracks_and_references() {
        let mut state = AppState::default();
        state.sync_local_tracks(
            vec![
                ("C:/Old/a.flac".to_owned(), local_track("Old A", 90_000)),
                ("C:/Old/b.flac".to_owned(), local_track("Old B", 90_000)),
            ],
            vec!["C:/Old".to_owned()],
        );
        let old_ids: Vec<TrackId> = state
            .library
            .local_sources
            .iter()
            .map(|source| source.track_id)
            .collect();
        assert_eq!(old_ids.len(), 2);
        let playlist_id = state.create_playlist("Old Mix", "", old_ids.clone());
        state.library.recent_ids = old_ids.clone();
        state.playback.set_queue(old_ids.clone(), 0, None);
        state.playback.is_playing = true;

        let outcome = state.sync_local_tracks(
            vec![(
                "D:/New/c.flac".to_owned(),
                local_track("New C", 100_000),
            )],
            vec![" D:/New/ ".to_owned()],
        );

        assert_eq!(state.library.local_roots, vec!["D:/New".to_owned()]);
        assert_eq!(outcome.removed_track_ids.len(), 2);
        assert!(old_ids.iter().all(|id| state.library.track(*id).is_none()));
        assert!(state.library.recent_ids.is_empty());
        assert!(state.playback.queue.is_empty());
        assert!(state.playback.current_id().is_none());
        assert!(!state.playback.is_playing);
        assert!(state.playlist(&playlist_id).unwrap().track_ids.is_empty());
        let new_source = state.library.local_sources.first().unwrap();
        assert_eq!(new_source.path, "D:/New/c.flac");
        assert_eq!(
            state.library.track(new_source.track_id).unwrap().title,
            "New C"
        );
    }

    #[test]
    fn playing_playlist_skips_unlinked_local_tracks() {
        let mut state = AppState::default();
        state.library.tracks.push(Track {
            id: TrackId(1),
            title: "Ghost".to_owned(),
            local: true,
            ..Track::default()
        });
        state.sync_local_tracks(
            vec![("C:/Music/a.flac".to_owned(), local_track("A", 90_000))],
            vec!["C:/Music".to_owned()],
        );
        let local_id = state.library.local_sources[0].track_id;
        let playlist_id = state.create_playlist("Mixed", "", vec![TrackId(1), local_id]);
        state.play_playlist(&playlist_id, 0);
        assert_eq!(state.current_track().map(|track| track.id), Some(local_id));
        assert_eq!(state.playback.queue, vec![local_id]);
    }

    #[test]
    fn sync_local_tracks_clears_queue_entries_without_sources() {
        let mut state = AppState::default();
        state.library.tracks.push(Track {
            id: TrackId(1),
            title: "Ghost".to_owned(),
            local: true,
            ..Track::default()
        });
        state.playback.set_queue(vec![TrackId(1)], 0, None);
        state.sync_local_tracks(
            vec![("C:/Music/a.flac".to_owned(), local_track("A", 90_000))],
            vec!["C:/Music".to_owned()],
        );
        assert!(state.playback.queue.is_empty());
        assert_eq!(state.playback.current_id(), None);
        assert!(!state.playback.is_playing);
    }

    #[test]
    fn syncing_local_tracks_remaps_playback_queue_when_current_is_removed() {
        let mut state = AppState::default();
        let outcome = state.sync_local_tracks(
            vec![
                ("C:/Music/a.flac".to_owned(), local_track("A", 90_000)),
                ("C:/Music/b.flac".to_owned(), local_track("B", 90_000)),
            ],
            vec!["C:/Music".to_owned()],
        );
        assert_eq!(outcome.added, 2);
        let a = state
            .library
            .local_sources
            .iter()
            .find(|source| source.path == "C:/Music/a.flac")
            .map(|source| source.track_id)
            .unwrap();
        let b = state
            .library
            .local_sources
            .iter()
            .find(|source| source.path == "C:/Music/b.flac")
            .map(|source| source.track_id)
            .unwrap();
        state.playback.set_queue(vec![a, b], 1, None);
        state.playback.position_ms = 50_000;

        let outcome = state.sync_local_tracks(
            vec![("C:/Music/a.flac".to_owned(), local_track("A", 90_000))],
            vec!["C:/Music".to_owned()],
        );
        assert_eq!(outcome.removed_track_ids, vec![b]);
        assert_eq!(state.playback.queue, vec![a]);
        assert_eq!(state.playback.current_id(), Some(a));
        assert_eq!(state.playback.position_ms, 0);
    }

    #[test]
    fn playlist_tracks_can_be_removed_and_reordered() {
        let mut state = test_state();
        let playlist_id = playlist_id("mix-night");
        let original = state.playlist(&playlist_id).unwrap().track_ids.clone();
        assert_eq!(original, vec![TrackId(1), TrackId(2), TrackId(3)]);

        let first = original[0];
        let last = original[original.len() - 1];
        assert!(state.move_track_in_playlist(&playlist_id, 0, 2));
        let reordered = &state.playlist(&playlist_id).unwrap().track_ids;
        assert_eq!(reordered[2], first);
        assert_eq!(reordered[0], original[1]);
        assert!(!state.move_track_in_playlist(&playlist_id, 1, 1));

        assert_eq!(
            state.remove_tracks_from_playlist(&playlist_id, &[first, last]),
            2
        );
        assert!(!state.remove_track_from_playlist(&playlist_id, last));
        assert_eq!(state.playlist(&playlist_id).unwrap().track_ids.len(), 1);
    }

    #[test]
    fn local_sync_splits_cue_ranges_and_keeps_stable_ids() {
        let mut library = Library::default();
        let mut first = local_track("First", 60_000);
        first.source_start_ms = 0;
        let mut second = local_track("Second", 90_000);
        second.source_start_ms = 60_000;
        let outcome = library.sync_local_tracks(
            vec![
                ("C:/Music/disc.ape".to_owned(), first),
                ("C:/Music/disc.ape".to_owned(), second),
            ],
            vec!["C:/Music".to_owned()],
        );
        assert_eq!(outcome.added, 2);
        assert_eq!(library.local_sources.len(), 2);
        assert_ne!(
            library.local_sources[0].track_id,
            library.local_sources[1].track_id
        );
        let first_id = library.local_sources[0].track_id;
        let second_id = library.local_sources[1].track_id;
        library
            .tracks
            .iter_mut()
            .find(|track| track.id == first_id)
            .unwrap()
            .liked = true;

        let mut rescanned_first = local_track("First Renamed", 61_000);
        rescanned_first.source_start_ms = 0;
        let mut rescanned_second = local_track("Second Renamed", 91_000);
        rescanned_second.source_start_ms = 60_000;
        let outcome = library.sync_local_tracks(
            vec![
                ("C:/Music/disc.ape".to_owned(), rescanned_first),
                ("C:/Music/disc.ape".to_owned(), rescanned_second),
            ],
            vec!["C:/Music".to_owned()],
        );
        assert_eq!(outcome.updated, 2);
        assert_eq!(library.local_sources[0].track_id, first_id);
        assert_eq!(library.local_sources[1].track_id, second_id);
        assert_eq!(library.track(first_id).unwrap().title, "First Renamed");
        assert!(library.track(first_id).unwrap().liked);
    }

    #[test]
    fn local_sync_preserves_cached_online_sources_and_lookup() {
        let mut library = Library::default();
        let cached_id = TrackId(4096);
        library.tracks.push(Track {
            id: cached_id,
            title: "Cached Song".to_owned(),
            local: true,
            source_start_ms: 0,
            ..Track::default()
        });
        library.local_sources.push(LocalSource {
            track_id: cached_id,
            path: "C:/Cache/online-1234.mp3".to_owned(),
            start_ms: 0,
            cached: true,
            provider_id: "gd-studio".to_owned(),
            remote_id: "remote-42".to_owned(),
            cover_path: Some("C:/Cache/cover-1234.jpg".to_owned()),
        });

        let outcome = library.sync_local_tracks(
            vec![("C:/Music/a.flac".to_owned(), local_track("A", 90_000))],
            vec!["C:/Music".to_owned()],
        );
        assert_eq!(outcome.added, 1);
        assert!(library.track(cached_id).is_some());
        let source = library
            .cached_online_source("gd-studio", "remote-42")
            .expect("cached source survives scan");
        assert_eq!(source.track_id, cached_id);
        assert_eq!(source.path, "C:/Cache/online-1234.mp3");
        assert_eq!(source.cover_path.as_deref(), Some("C:/Cache/cover-1234.jpg"));
        assert_eq!(
            library.source_cover_path(cached_id),
            Some("C:/Cache/cover-1234.jpg")
        );
        assert!(library.is_track_visible(cached_id));

        let outcome = library.sync_local_tracks(Vec::new(), Vec::new());
        assert!(outcome.removed_track_ids.len() == 1);
        assert!(library.track(cached_id).is_some());
    }

    #[test]
    fn purge_missing_cached_sources_cleans_library_playlists_and_queue() {
        let mut state = test_state();
        let dir = std::env::temp_dir().join(format!(
            "x-music-core-cache-purge-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let existing_path = dir.join("online-existing.mp3");
        std::fs::write(&existing_path, b"data").unwrap();
        let missing_path = dir.join("online-missing.mp3");
        let existing_id = TrackId(101);
        let missing_id = TrackId(102);
        for (id, title, path) in [
            (existing_id, "Existing Cache", existing_path),
            (missing_id, "Missing Cache", missing_path),
        ] {
            state.library.tracks.push(Track {
                id,
                title: title.to_owned(),
                local: true,
                ..Track::default()
            });
            state.library.local_sources.push(LocalSource {
                track_id: id,
                path: path.to_string_lossy().into_owned(),
                start_ms: 0,
                cached: true,
                provider_id: "gd-studio".to_owned(),
                remote_id: id.0.to_string(),
                cover_path: None,
            });
        }
        state.library.playlists[0].track_ids = vec![existing_id, missing_id, TrackId(1)];
        state.library.recent_ids = vec![missing_id, existing_id];
        state
            .playback
            .set_queue(vec![TrackId(1), missing_id, existing_id], 1, None);

        let removed = state.purge_missing_cached_sources();
        assert_eq!(removed, vec![missing_id]);
        assert!(state.library.track(existing_id).is_some());
        assert!(state.library.track(missing_id).is_none());
        assert!(
            !state
                .library
                .local_sources
                .iter()
                .any(|source| source.track_id == missing_id)
        );
        assert!(!state.library.playlists[0].track_ids.contains(&missing_id));
        assert!(!state.library.recent_ids.contains(&missing_id));
        assert!(!state.playback.queue.contains(&missing_id));
        assert!(!state.playback.is_playing);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn remove_local_source_cleans_track_references_and_queue() {
        let mut state = test_state();
        let local_id = TrackId(201);
        state.library.tracks.push(Track {
            id: local_id,
            title: "Delete Me".to_owned(),
            local: true,
            ..Track::default()
        });
        state.library.local_sources.push(LocalSource {
            track_id: local_id,
            path: "C:/Music/delete-me.flac".to_owned(),
            start_ms: 0,
            cached: false,
            provider_id: String::new(),
            remote_id: String::new(),
            cover_path: None,
        });
        state.library.playlists[0].track_ids.push(local_id);
        state.library.recent_ids.push(local_id);
        state
            .playback
            .set_queue(vec![local_id, TrackId(2)], 0, None);

        assert!(state.remove_local_source(local_id));
        assert!(!state.remove_local_source(local_id));
        assert!(state.library.track(local_id).is_none());
        assert!(!state.library.is_local_source_track(local_id));
        assert!(!state.library.playlists[0].track_ids.contains(&local_id));
        assert!(!state.library.recent_ids.contains(&local_id));
        assert_eq!(state.playback.queue, vec![TrackId(2)]);
        assert_eq!(state.playback.current_id(), Some(TrackId(2)));
        assert!(!state.playback.is_playing);
    }

    #[test]
    fn delete_playlist_keeps_tracks_and_clears_context() {
        let mut state = test_state();
        let playlist_id = playlist_id("mix-night");
        let original_tracks = state.library.tracks.clone();
        state.route = Route::Playlist;
        state.selected_playlist = Some(playlist_id.clone());
        state.playback.context_playlist = Some(playlist_id.clone());

        assert!(state.delete_playlist(&playlist_id));
        assert!(!state.delete_playlist(&playlist_id));
        assert!(state.playlist(&playlist_id).is_none());
        assert_eq!(state.selected_playlist, None);
        assert_eq!(state.playback.context_playlist, None);
        assert_eq!(state.library.tracks, original_tracks);
        assert_eq!(state.library.playlists.len(), 1);
    }

    #[test]
    fn ignored_local_track_stays_hidden_after_resync() {
        let mut library = Library::default();
        library.ignore_local_track("C:/Music/album.ape", 500);
        assert!(library.is_ignored_local_track("c:/music/album.ape", 500));

        let mut first = local_track("First", 500);
        first.source_start_ms = 0;
        let mut second = local_track("Second", 500);
        second.source_start_ms = 500;
        let outcome = library.sync_local_tracks(
            vec![
                ("C:/Music/album.ape".to_owned(), first),
                ("C:/Music/album.ape".to_owned(), second.clone()),
            ],
            vec!["C:/Music".to_owned()],
        );
        assert_eq!(outcome.added, 1);
        assert_eq!(library.local_sources.len(), 1);
        assert_eq!(library.local_sources[0].start_ms, 0);
        assert!(library.visible_tracks().iter().all(|track| track.source_start_ms == 0));
    }

    #[test]
    fn queue_removal_adjusts_current_and_clear_resets_playback() {
        let mut state = test_state();
        state.playback.set_queue(
            vec![TrackId(1), TrackId(2), TrackId(3)],
            1,
            Some(playlist_id("mix-night")),
        );
        assert!(state.playback.remove_queue_index(0));
        assert_eq!(state.playback.queue, vec![TrackId(2), TrackId(3)]);
        assert_eq!(state.playback.queue_index, 0);
        assert_eq!(state.playback.current_id(), Some(TrackId(2)));
        assert!(state.playback.is_playing);

        assert!(state.playback.remove_queue_index(0));
        assert_eq!(state.playback.queue, vec![TrackId(3)]);
        assert_eq!(state.playback.queue_index, 0);
        assert_eq!(state.playback.current_id(), Some(TrackId(3)));
        assert_eq!(state.playback.position_ms, 0);

        state.playback.set_queue(
            vec![TrackId(1), TrackId(2), TrackId(3)],
            1,
            Some(playlist_id("mix-night")),
        );
        assert!(state.playback.remove_queue_index(2));
        assert_eq!(state.playback.queue, vec![TrackId(1), TrackId(2)]);
        assert_eq!(state.playback.queue_index, 1);
        assert_eq!(state.playback.current_id(), Some(TrackId(2)));
        assert!(!state.playback.remove_queue_index(9));

        state.playback.clear_queue();
        assert!(state.playback.queue.is_empty());
        assert_eq!(state.playback.queue_index, 0);
        assert_eq!(state.playback.current_id(), None);
        assert!(!state.playback.is_playing);
        assert_eq!(state.playback.context_playlist, None);
    }
}
