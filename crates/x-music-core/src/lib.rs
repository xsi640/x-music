#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap, HashSet};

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
    Wav,
    Ogg,
    Aac,
    M4a,
    Aiff,
    Caf,
}

impl AudioFormat {
    pub const ALL: [Self; 9] = [
        Self::Flac,
        Self::Alac,
        Self::Mp3,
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
    pub pinned: bool,
    pub liked: bool,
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
    pub region: String,
    pub use_24_hour_clock: bool,
    pub follow_system_locale: bool,
    pub reduce_motion: bool,
    #[serde(deserialize_with = "crate::persistence::deserialize_crossfade_ms")]
    pub crossfade_ms: u16,
    /// Explicit opt-in map for optional online providers, keyed by stable provider id.
    pub provider_preferences: BTreeMap<String, bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeId::AuroraGlass,
            interface_locale: None,
            region: "zh-CN".into(),
            use_24_hour_clock: true,
            follow_system_locale: true,
            reduce_motion: false,
            crossfade_ms: 0,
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
        }
    }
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
    }

    pub fn play_track(&mut self, id: TrackId, tracks: &[Track]) {
        if self.current_id() == Some(id) {
            self.is_playing = true;
            return;
        }
        let queue = tracks.iter().map(|track| track.id).collect();
        let index = tracks.iter().position(|track| track.id == id).unwrap_or(0);
        self.set_queue(queue, index, None);
    }

    pub fn toggle(&mut self) {
        if self.current_id().is_some() {
            self.is_playing = !self.is_playing;
        }
    }

    pub fn next(&mut self, tracks: &[Track]) {
        if self.queue.is_empty() {
            return;
        }
        if self.repeat == RepeatMode::One {
            self.position_ms = 0;
            self.is_playing = true;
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
        self.position_ms = 0;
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
    pub fn demo() -> Self {
        let library = Library::demo();
        let mut playback = PlaybackSession::default();
        let featured = library
            .playlists
            .iter()
            .find(|playlist| playlist.id == playlist_id("late-night"))
            .map(|playlist| playlist.track_ids.clone())
            .unwrap_or_default();
        playback.set_queue(featured, 0, Some(playlist_id("late-night")));
        playback.is_playing = true;
        playback.position_ms = 54_000;
        Self {
            library,
            playback,
            route: Route::Discover,
            selected_playlist: None,
            history: Vec::new(),
            forward_history: Vec::new(),
            history_selection: Vec::new(),
            forward_selection: Vec::new(),
        }
    }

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

    pub fn play_track(&mut self, id: TrackId) {
        self.playback.play_track(id, &self.library.tracks);
        self.record_recent(id);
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
        if playlist.track_ids.is_empty() {
            return;
        }
        self.playback
            .set_queue(playlist.track_ids.clone(), start, Some(id.clone()));
        if let Some(track_id) = playlist.track_ids.get(start).copied() {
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

    pub fn toggle_playlist_like(&mut self, id: &PlaylistId) {
        if let Some(playlist) = self
            .library
            .playlists
            .iter_mut()
            .find(|playlist| &playlist.id == id)
        {
            playlist.liked = !playlist.liked;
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
        let outcome = self.library.sync_local_tracks(incoming, roots);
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
            } else if let Some(index) = new_index {
                self.playback.queue_index = index;
                if self.playback.current_id() != old_current {
                    self.playback.position_ms = 0;
                }
            } else {
                self.playback.queue_index = old_index.min(self.playback.queue.len() - 1);
                self.playback.position_ms = 0;
            }
        }
        outcome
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
            pinned: false,
            liked: false,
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
        self.library.tracks.iter().filter(|track| track.liked).collect()
    }

    pub fn recent_tracks(&self) -> Vec<&Track> {
        self.library
            .recent_ids
            .iter()
            .filter_map(|id| self.library.track(*id))
            .collect()
    }

    fn record_recent(&mut self, id: TrackId) {
        self.library.recent_ids.retain(|existing| *existing != id);
        self.library.recent_ids.insert(0, id);
        self.library.recent_ids.truncate(40);
    }
}

pub const DEMO_PLAYLIST_IDS: [&str; 6] = [
    "late-night",
    "night-drive",
    "2am-road",
    "rain-study",
    "neon-walk",
    "deep-focus",
];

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

    pub fn has_local_sources(&self) -> bool {
        !self.local_sources.is_empty()
    }

    pub fn is_local_source_track(&self, id: TrackId) -> bool {
        self.local_sources.iter().any(|source| source.track_id == id)
    }

    /// Tracks that should be shown to the user. Once a real local library has
    /// been synced, bundled demo tracks are hidden from browsing, search, and
    /// playlist creation; they remain untouched in storage so removing all
    /// local roots can restore the demo experience.
    pub fn visible_tracks(&self) -> Vec<&Track> {
        let has_local = self.has_local_sources();
        self.tracks
            .iter()
            .filter(|track| {
                !has_local || self.is_local_source_track(track.id) || !track.local
            })
            .collect()
    }

    pub fn is_track_visible(&self, id: TrackId) -> bool {
        !self.has_local_sources()
            || self.is_local_source_track(id)
            || self.track(id).is_some_and(|track| !track.local)
    }

    pub fn is_playlist_visible(&self, playlist: &Playlist) -> bool {
        if !self.has_local_sources() {
            return true;
        }
        if !DEMO_PLAYLIST_IDS.contains(&playlist.id.0.as_str()) {
            return true;
        }
        playlist
            .track_ids
            .iter()
            .any(|id| self.is_local_source_track(*id))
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
        let old_sources = std::mem::take(&mut self.local_sources);
        let old_ids: HashSet<TrackId> = old_sources.iter().map(|source| source.track_id).collect();
        let mut existing: HashMap<String, (TrackId, bool, u16)> = HashMap::new();
        for source in &old_sources {
            if let Some(track) = self.tracks.iter().find(|track| track.id == source.track_id) {
                existing.insert(
                    source.path.clone(),
                    (track.id, track.liked, track.added_days_ago),
                );
            }
        }

        self.tracks.retain(|track| !old_ids.contains(&track.id));
        let mut used_ids: HashSet<TrackId> = self.tracks.iter().map(|track| track.id).collect();
        let mut new_sources = Vec::new();
        let mut new_tracks = Vec::new();
        let mut seen_paths = HashSet::new();
        let mut added = 0;
        let mut updated = 0;

        for (raw_path, mut track) in incoming {
            let path = raw_path.trim().to_string();
            if path.is_empty() || !seen_paths.insert(path.clone()) {
                continue;
            }
            let existing_entry = existing.remove(&path);
            let (id, is_existing) = match existing_entry {
                Some((id, liked, added_days_ago)) => {
                    track.liked = liked;
                    track.added_days_ago = added_days_ago;
                    (id, true)
                }
                None => {
                    let mut candidate = stable_local_track_id(&path);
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
            });
            new_tracks.push(track);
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

    pub fn demo() -> Self {
        let tracks = demo_tracks();
        let recent_ids = vec![
            TrackId(1),
            TrackId(2),
            TrackId(5),
            TrackId(3),
            TrackId(6),
            TrackId(4),
            TrackId(7),
        ];
        let playlists = vec![
            Playlist {
                id: playlist_id("late-night"),
                name: "深夜漫游".into(),
                description: "从极光到潮汐，留给夜晚不急着结束的人。".into(),
                curator: "林屿".into(),
                track_ids: vec![TrackId(1), TrackId(2), TrackId(3), TrackId(4)],
                tags: vec!["夜间".into(), "氛围".into()],
                updated_days_ago: 3,
                kind: PlaylistKind::Curated,
                pinned: true,
                liked: true,
            },
            Playlist {
                id: playlist_id("night-drive"),
                name: "夜行公路".into(),
                description: "给凌晨还不想睡的人。合成器、城市余光，和一段没有目的地的路。".into(),
                curator: "林屿".into(),
                track_ids: vec![TrackId(2), TrackId(5), TrackId(4), TrackId(1), TrackId(7)],
                tags: vec!["合成器浪潮".into(), "夜间行驶".into()],
                updated_days_ago: 6,
                kind: PlaylistKind::Curated,
                pinned: true,
                liked: true,
            },
            Playlist {
                id: playlist_id("2am-road"),
                name: "凌晨两点的公路".into(),
                description: "由你创建。沿着城市边缘，把音量调到刚刚好。".into(),
                curator: "You".into(),
                track_ids: vec![TrackId(5), TrackId(2), TrackId(9), TrackId(7)],
                tags: vec!["夜行".into(), "合成器".into()],
                updated_days_ago: 2,
                kind: PlaylistKind::User,
                pinned: false,
                liked: true,
            },
            Playlist {
                id: playlist_id("rain-study"),
                name: "雨夜书房".into(),
                description: "雨声、翻页声与低饱和旋律，适合长时间专注。".into(),
                curator: "林屿".into(),
                track_ids: vec![TrackId(6), TrackId(3), TrackId(10), TrackId(1)],
                tags: vec!["专注".into(), "雨夜".into()],
                updated_days_ago: 11,
                kind: PlaylistKind::Curated,
                pinned: false,
                liked: false,
            },
            Playlist {
                id: playlist_id("neon-walk"),
                name: "霓虹夜行".into(),
                description: "高对比度的电子脉冲，为夜间步行提供节拍。".into(),
                curator: "X-MUSIC 编辑部".into(),
                track_ids: vec![TrackId(5), TrackId(2), TrackId(9), TrackId(8)],
                tags: vec!["电子".into(), "霓虹".into()],
                updated_days_ago: 8,
                kind: PlaylistKind::Curated,
                pinned: false,
                liked: true,
            },
            Playlist {
                id: playlist_id("deep-focus"),
                name: "Deep Focus".into(),
                description: "Minimal motion for long sessions. No lyrics, no distraction.".into(),
                curator: "X-MUSIC Editorial".into(),
                track_ids: vec![TrackId(10), TrackId(6), TrackId(9)],
                tags: vec!["Focus".into(), "Ambient".into()],
                updated_days_ago: 15,
                kind: PlaylistKind::Curated,
                pinned: false,
                liked: false,
            },
        ];

        Self {
            tracks,
            playlists,
            recent_ids,
            settings: Settings::default(),
            local_roots: Vec::new(),
            local_sources: Vec::new(),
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

fn stable_local_track_id(path: &str) -> TrackId {
    let mut hash = 2_166_136_261u32;
    for byte in path.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    TrackId(0x8000_0000 | (hash & 0x7fff_ffff))
}

fn playlist_id(value: &str) -> PlaylistId {
    PlaylistId(value.into())
}

fn demo_tracks() -> Vec<Track> {
    vec![
        Track {
            id: TrackId(1),
            title: "极光之后".into(),
            artist: "LUNE".into(),
            album: "After the Aurora".into(),
            duration_ms: 246_000,
            format: AudioFormat::Flac,
            bit_depth: Some(24),
            sample_rate_khz: Some(96),
            year: 2026,
            genre: "氛围电子 · Dream Pop".into(),
            cover: CoverId::Polaris,
            liked: true,
            local: true,
            added_days_ago: 4,
            lyrics: vec![
                lyric(0, "风穿过静默的站台", "Wind drifts across the silent platform"),
                lyric(17_000, "我们在极光里醒来", "We wake beneath the aurora"),
                lyric(34_000, "把整片夜空，唱成海", "And sing the whole night sky into an ocean"),
                lyric(52_000, "所有的光，都向你而来", "Every light is moving toward you"),
                lyric(71_000, "别急着许愿，夜还很长", "Don’t wish too soon, the night is young"),
                lyric(92_000, "等风把答案，轻轻送回来", "Let the wind bring the answer home"),
                lyric(118_000, "遥远的星，落入掌心里", "Distant stars fall into open hands"),
                lyric(146_000, "我们在天亮以前，继续歌唱", "We keep singing before the morning comes"),
            ],
        },
        Track {
            id: TrackId(2),
            title: "夜行公路".into(),
            artist: "KIRA".into(),
            album: "After Dark".into(),
            duration_ms: 222_000,
            format: AudioFormat::Flac,
            bit_depth: Some(24),
            sample_rate_khz: Some(96),
            year: 2026,
            genre: "Synthwave · 夜间流行".into(),
            cover: CoverId::Night,
            liked: true,
            local: true,
            added_days_ago: 7,
            lyrics: vec![
                lyric(0, "路牌在灯下向后退去", "Street signs retreat beneath the lights"),
                lyric(21_000, "夜行公路没有终点", "The night road keeps on running"),
                lyric(42_000, "把城市留在后视镜里", "Leave the city in the rearview"),
                lyric(64_000, "我们比黎明更早出发", "We leave before the morning finds us"),
                lyric(88_000, "收音机里还有未熄灭的星", "A restless star still hums on the radio"),
                lyric(112_000, "沿着光，一直开下去", "Keep driving along the light"),
            ],
        },
        Track {
            id: TrackId(3),
            title: "夜航星".into(),
            artist: "陈逾".into(),
            album: "潮湿的房间".into(),
            duration_ms: 238_000,
            format: AudioFormat::Flac,
            bit_depth: Some(24),
            sample_rate_khz: Some(48),
            year: 2025,
            genre: "独立流行 · 卧室电子".into(),
            cover: CoverId::Rain,
            liked: false,
            local: true,
            added_days_ago: 12,
            lyrics: vec![
                lyric(0, "窗外的雨还没停", "The rain outside has not stopped"),
                lyric(23_000, "我把灯光调暗一点", "I dim the room a little more"),
                lyric(47_000, "夜航星越过屋顶", "A night-bound star clears the roof"),
                lyric(72_000, "替我保管未寄出的信", "Keep the letter I never sent"),
                lyric(98_000, "等潮水漫过海岸线", "Wait for the tide to cross the shore"),
                lyric(126_000, "我会在清晨回来", "I will be back by morning"),
            ],
        },
        Track {
            id: TrackId(4),
            title: "午夜电台".into(),
            artist: "木星电台".into(),
            album: "Soft Orbit".into(),
            duration_ms: 252_000,
            format: AudioFormat::Alac,
            bit_depth: Some(24),
            sample_rate_khz: Some(48),
            year: 2026,
            genre: "梦幻流行 · City Pop".into(),
            cover: CoverId::Orbit,
            liked: false,
            local: true,
            added_days_ago: 9,
            lyrics: vec![
                lyric(0, "这里是午夜电台", "This is Midnight Radio"),
                lyric(24_000, "接下来请听一首慢歌", "Stay for one slow song"),
                lyric(49_000, "木星的环静静转动", "The rings of Jupiter turn in silence"),
                lyric(77_000, "有人把频率调得很近", "Someone tunes the frequency closer"),
                lyric(105_000, "越过云层，越过梦", "Beyond the clouds and into dreams"),
                lyric(133_000, "晚安，仍未睡去的人", "Goodnight to everyone still awake"),
            ],
        },
        Track {
            id: TrackId(5),
            title: "夜行频率".into(),
            artist: "霓虹脉冲".into(),
            album: "FM 88.8".into(),
            duration_ms: 236_000,
            format: AudioFormat::Flac,
            bit_depth: Some(24),
            sample_rate_khz: Some(96),
            year: 2026,
            genre: "Synth Pop · Electronic".into(),
            cover: CoverId::Signal,
            liked: true,
            local: true,
            added_days_ago: 2,
            lyrics: vec![
                lyric(0, "信号穿过凌晨的隧道", "Signal through the midnight tunnel"),
                lyric(20_000, "霓虹在后视镜里燃烧", "Neon burning in the rearview"),
                lyric(41_000, "把心跳，调到同一个频率", "Tune my heartbeat to your frequency"),
                lyric(63_000, "城市睡去，我们还醒着", "The city sleeps, we stay awake"),
                lyric(87_000, "沿着光，一直开下去", "Keep driving along the light"),
                lyric(112_000, "FM 88.8，晚安", "FM 88.8, goodnight"),
            ],
        },
        Track {
            id: TrackId(6),
            title: "雨夜之前".into(),
            artist: "SØL".into(),
            album: "Tidal".into(),
            duration_ms: 211_000,
            format: AudioFormat::Flac,
            bit_depth: Some(16),
            sample_rate_khz: Some(44),
            year: 2025,
            genre: "Chillwave · Ambient Pop".into(),
            cover: CoverId::Tidal,
            liked: false,
            local: true,
            added_days_ago: 18,
            lyrics: vec![
                lyric(0, "潮汐抵达以前", "Before the tide arrives"),
                lyric(22_000, "天空把蓝色压低", "The sky lowers every shade of blue"),
                lyric(46_000, "我们站在雨夜之前", "We stand before the rain"),
                lyric(73_000, "听见海面慢慢呼吸", "Hear the ocean slowly breathe"),
                lyric(101_000, "让所有远去的声音", "Let every fading sound"),
                lyric(130_000, "在下一秒回到这里", "Return here in the next second"),
            ],
        },
        Track {
            id: TrackId(7),
            title: "零点以后".into(),
            artist: "岛雾".into(),
            album: "琥珀旅馆".into(),
            duration_ms: 246_000,
            format: AudioFormat::Flac,
            bit_depth: Some(24),
            sample_rate_khz: Some(48),
            year: 2025,
            genre: "Neo Soul · 独立流行".into(),
            cover: CoverId::Amber,
            liked: false,
            local: true,
            added_days_ago: 22,
            lyrics: vec![
                lyric(0, "零点以后，街灯变慢", "After midnight, the streetlights slow"),
                lyric(25_000, "旅馆的窗还亮着一盏", "One lamp still burns in the hotel window"),
                lyric(51_000, "旧唱片停在最后一圈", "The record waits on its final turn"),
                lyric(79_000, "我们轻声说晚安", "We say goodnight under our breath"),
                lyric(108_000, "琥珀色的夜，别醒来", "Amber night, don’t wake just yet"),
            ],
        },
        Track {
            id: TrackId(8),
            title: "Neon Tide".into(),
            artist: "SØL".into(),
            album: "Tidal".into(),
            duration_ms: 214_000,
            format: AudioFormat::Mp3,
            bit_depth: None,
            sample_rate_khz: Some(44),
            year: 2025,
            genre: "Electronic · Chillwave".into(),
            cover: CoverId::Tidal,
            liked: false,
            local: true,
            added_days_ago: 25,
            lyrics: vec![
                lyric(0, "Silver water at the edge of town", "城边的水面泛着银光"),
                lyric(24_000, "Neon tide is pulling us down", "霓虹潮汐将我们轻轻拉近"),
                lyric(49_000, "Hold the quiet in your hands", "把安静握在掌心"),
                lyric(77_000, "Let the current understand", "让潮水读懂所有未尽的话"),
                lyric(106_000, "We drift until the morning light", "我们漂流直到晨光出现"),
            ],
        },
        Track {
            id: TrackId(9),
            title: "Silent Static".into(),
            artist: "NORTH 47".into(),
            album: "Static Bloom".into(),
            duration_ms: 198_000,
            format: AudioFormat::Flac,
            bit_depth: Some(24),
            sample_rate_khz: Some(96),
            year: 2026,
            genre: "Post Rock · Minimal".into(),
            cover: CoverId::Static,
            liked: false,
            local: true,
            added_days_ago: 6,
            lyrics: vec![
                lyric(0, "White noise on an empty street", "空街上的白噪音"),
                lyric(29_000, "Every signal finds its shape", "每个信号最终显出轮廓"),
                lyric(62_000, "Bloom in silence, fade in light", "在静默中盛开，在光里淡去"),
                lyric(96_000, "Nothing lost and nothing late", "没有遗失，也没有迟到"),
            ],
        },
        Track {
            id: TrackId(10),
            title: "Midnight Bloom".into(),
            artist: "MIRA VALE".into(),
            album: "Amber Hotel".into(),
            duration_ms: 228_000,
            format: AudioFormat::Alac,
            bit_depth: Some(24),
            sample_rate_khz: Some(48),
            year: 2025,
            genre: "Alternative R&B · Dream Pop".into(),
            cover: CoverId::Amber,
            liked: true,
            local: true,
            added_days_ago: 14,
            lyrics: vec![
                lyric(0, "Midnight bloom in an amber room", "琥珀色的房间，午夜盛开"),
                lyric(26_000, "Soft light moving over you", "微光缓缓掠过你"),
                lyric(54_000, "Stay until the record ends", "留到唱片转完最后一圈"),
                lyric(84_000, "We can start the night again", "我们可以把夜晚重新播放"),
                lyric(116_000, "Midnight bloom, don’t fade too soon", "午夜花开，别太早散去"),
            ],
        },
    ]
}

fn lyric(at_ms: u32, original: &str, translation: &str) -> LyricLine {
    LyricLine {
        at_ms,
        original: original.into(),
        translation: Some(translation.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_starts_playing_featured_track() {
        let state = AppState::demo();
        assert_eq!(state.current_track().unwrap().title, "极光之后");
        assert!(state.playback.is_playing);
    }

    #[test]
    fn queue_advances_and_respects_repeat_one() {
        let mut playback = PlaybackSession::default();
        let tracks = demo_tracks();
        playback.set_queue(vec![TrackId(1), TrackId(2)], 0, None);
        playback.advance(246_000, &tracks);
        assert_eq!(playback.current_id(), Some(TrackId(2)));
        playback.repeat = RepeatMode::One;
        playback.advance(222_000, &tracks);
        assert_eq!(playback.current_id(), Some(TrackId(2)));
        assert_eq!(playback.position_ms, 0);
    }

    #[test]
    fn search_matches_tracks_and_playlists_in_both_languages() {
        let state = AppState::demo();
        let chinese = state.search("夜", SearchFilter::All);
        assert!(chinese.track_ids.len() >= 5);
        assert!(chinese.playlist_ids.len() >= 4);
        let english = state.search("aurora", SearchFilter::All);
        assert!(english.track_ids.contains(&TrackId(1)));
        assert!(english.playlist_ids.contains(&playlist_id("late-night")));
        let playlists = state.search("夜", SearchFilter::Playlists);
        assert!(playlists.track_ids.is_empty());
    }

    #[test]
    fn creating_a_playlist_preserves_selection_order() {
        let mut state = AppState::demo();
        let before = state.library.playlists.len();
        let id = state.create_playlist(
            "  新歌单  ",
            " 测试描述 ",
            vec![TrackId(5), TrackId(1), TrackId(3)],
        );
        assert_eq!(state.library.playlists.len(), before + 1);
        let playlist = state.playlist(&id).unwrap();
        assert_eq!(playlist.name, "新歌单");
        assert_eq!(playlist.description, "测试描述");
        assert_eq!(playlist.track_ids, vec![TrackId(5), TrackId(1), TrackId(3)]);
    }

    #[test]
    fn liking_and_recent_are_stateful() {
        let mut state = AppState::demo();
        assert!(state.library.track(TrackId(1)).unwrap().liked);
        state.toggle_like(TrackId(1));
        assert!(!state.library.track(TrackId(1)).unwrap().liked);
        state.play_track(TrackId(7));
        assert_eq!(state.library.recent_ids[0], TrackId(7));
        assert_eq!(
            state
                .library
                .recent_ids
                .iter()
                .filter(|id| **id == TrackId(7))
                .count(),
            1
        );
    }

    #[test]
    fn navigation_history_is_reversible() {
        let mut state = AppState::demo();
        state.navigate(Route::Library);
        state.open_playlist(playlist_id("night-drive"));
        assert_eq!(state.route, Route::Playlist);
        state.back();
        assert_eq!(state.route, Route::Library);
        state.forward();
        assert_eq!(state.route, Route::Playlist);
        assert_eq!(state.selected_playlist, Some(playlist_id("night-drive")));
    }

    #[test]
    fn lyrics_pick_latest_started_line() {
        let state = AppState::demo();
        let track = state.current_track().unwrap();
        assert_eq!(track.active_lyric_index(0), 0);
        assert_eq!(track.active_lyric_index(35_000), 2);
        assert_eq!(track.active_lyric_index(999_000), track.lyrics.len() - 1);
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
    fn local_sync_preserves_ids_likes_and_removes_deleted_tracks() {
        let mut library = Library::demo();
        let demo_count = library.tracks.len();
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
        assert_eq!(library.tracks.len(), demo_count + 2);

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
        assert_eq!(library.tracks.len(), demo_count + 1);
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
        let mut state = AppState::demo();
        let playlist_id = state.library.playlists[0].id.clone();
        let original = state.library.playlists[0].track_ids.clone();
        assert!(original.len() >= 3);

        let first = original[0];
        let last = original[original.len() - 1];
        assert!(state.move_track_in_playlist(&playlist_id, 0, 2));
        let reordered = &state.library.playlists[0].track_ids;
        assert_eq!(reordered[2], first);
        assert_eq!(reordered[0], original[1]);
        assert!(!state.move_track_in_playlist(&playlist_id, 1, 1));

        assert_eq!(
            state.remove_tracks_from_playlist(&playlist_id, &[first, last]),
            2
        );
        assert!(!state.remove_track_from_playlist(&playlist_id, last));
        assert_eq!(
            state.library.playlists[0].track_ids.len(),
            original.len() - 2
        );
    }
}
