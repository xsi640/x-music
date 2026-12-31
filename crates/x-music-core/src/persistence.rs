use std::collections::HashSet;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

use crate::{AppState, Library, PlaybackSession, Route, Settings, ThemeId, TrackId};

pub const PERSISTED_STATE_SCHEMA_VERSION: u32 = 1;
pub const MAX_CROSSFADE_MS: u16 = 3_000;

const LEGACY_DEMO_PLAYLIST_IDS: [&str; 6] = [
    "late-night",
    "night-drive",
    "2am-road",
    "rain-study",
    "neon-walk",
    "deep-focus",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistedState {
    pub schema_version: u32,
    pub state: AppState,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            schema_version: PERSISTED_STATE_SCHEMA_VERSION,
            state: AppState::default(),
        }
    }
}

impl PersistedState {
    pub const SCHEMA_VERSION: u32 = PERSISTED_STATE_SCHEMA_VERSION;

    pub fn from_state(state: &AppState) -> Self {
        let mut state = state.clone();
        if state.route == Route::Search {
            state.exit_search();
        }
        let track_ids: HashSet<TrackId> = state.library.tracks.iter().map(|track| track.id).collect();
        let visible_track_ids: HashSet<TrackId> = state
            .library
            .tracks
            .iter()
            .filter(|track| state.library.is_track_visible(track.id))
            .map(|track| track.id)
            .collect();
        for playlist in &mut state.library.playlists {
            playlist.track_ids.retain(|id| track_ids.contains(id));
        }
        state.library.recent_ids.retain(|id| track_ids.contains(id));
        let original_index = state.playback.queue_index;
        let original_queue = std::mem::take(&mut state.playback.queue);
        let original_len = original_queue.len();
        let mut retained_current = None;
        for (index, id) in original_queue.into_iter().enumerate() {
            if visible_track_ids.contains(&id) {
                if index == original_index {
                    retained_current = Some(state.playback.queue.len());
                }
                state.playback.queue.push(id);
            }
        }
        if state.playback.queue.is_empty() {
            state.playback.queue_index = 0;
            state.playback.position_ms = 0;
        } else if let Some(index) = retained_current {
            state.playback.queue_index = index;
        } else {
            state.playback.queue_index = original_index.min(state.playback.queue.len() - 1);
            state.playback.position_ms = 0;
        }
        if state.playback.queue.len() != original_len {
            state.playback.shuffle_history.clear();
        }
        Self {
            schema_version: Self::SCHEMA_VERSION,
            state,
        }
    }

    pub fn validate_version(&self) -> Result<(), PersistenceError> {
        validate_schema_version(self.schema_version)
    }

    pub fn restore(self) -> Result<AppState, PersistenceError> {
        self.validate_version()?;
        Ok(sanitize_state(self.state))
    }

    pub fn to_json(&self) -> Result<String, PersistenceError> {
        serde_json::to_string(self).map_err(PersistenceError::Serialization)
    }

    pub fn from_json(json: &str) -> Result<Self, PersistenceError> {
        let object: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(json).map_err(PersistenceError::MalformedJson)?;
        if let Some(raw_version) = object.get("schema_version") {
            let version = serde_json::from_value(raw_version.clone())
                .map_err(PersistenceError::MalformedJson)?;
            validate_schema_version(version)?;
        }
        let persisted: Self = serde_json::from_value(serde_json::Value::Object(object))
            .map_err(PersistenceError::MalformedJson)?;
        persisted.validate_version()?;
        Ok(persisted)
    }
}

fn validate_schema_version(found: u32) -> Result<(), PersistenceError> {
    if found == PERSISTED_STATE_SCHEMA_VERSION {
        Ok(())
    } else {
        Err(PersistenceError::UnsupportedSchemaVersion {
            found,
            supported: PERSISTED_STATE_SCHEMA_VERSION,
        })
    }
}

#[derive(Debug)]
pub enum PersistenceError {
    MalformedJson(serde_json::Error),
    Serialization(serde_json::Error),
    UnsupportedSchemaVersion { found: u32, supported: u32 },
}

impl fmt::Display for PersistenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MalformedJson(error) => write!(f, "invalid persisted state JSON: {error}"),
            Self::Serialization(error) => {
                write!(f, "failed to serialize persisted state: {error}")
            }
            Self::UnsupportedSchemaVersion { found, supported } => write!(
                f,
                "unsupported persisted state schema version {found}; expected {supported}"
            ),
        }
    }
}

impl std::error::Error for PersistenceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::MalformedJson(error) | Self::Serialization(error) => Some(error),
            Self::UnsupportedSchemaVersion { .. } => None,
        }
    }
}

pub fn restore_state(json: &str) -> Result<AppState, PersistenceError> {
    PersistedState::from_json(json)?.restore()
}

pub fn sanitize_state(mut state: AppState) -> AppState {
    sanitize_library(&mut state.library);
    sanitize_playback(&mut state.playback, &state.library);

    let valid_playlist_selection = state.route == Route::Playlist
        && state
            .selected_playlist
            .as_ref()
            .is_some_and(|id| state.library.playlists.iter().any(|item| &item.id == id));
    if !valid_playlist_selection {
        state.selected_playlist = None;
    }

    state.history.clear();
    state.forward_history.clear();
    state.history_selection.clear();
    state.forward_selection.clear();
    state
}

pub(crate) fn deserialize_theme_or_default<'de, D>(deserializer: D) -> Result<ThemeId, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    let Some(theme) = value.as_str() else {
        return Ok(ThemeId::default());
    };
    let normalized: String = theme
        .trim()
        .chars()
        .filter(|ch| !matches!(ch, '-' | '_' | ' '))
        .map(|ch| ch.to_ascii_lowercase())
        .collect();
    Ok(match normalized.as_str() {
        "auroraglass" => ThemeId::AuroraGlass,
        "neonpulse" => ThemeId::NeonPulse,
        "vinylatelier" => ThemeId::VinylAtelier,
        "editorialmono" => ThemeId::EditorialMono,
        _ => ThemeId::default(),
    })
}

pub(crate) fn deserialize_crossfade_ms<'de, D>(deserializer: D) -> Result<u16, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::Number(number) => {
            if let Some(value) = number.as_u64() {
                value.min(u64::from(MAX_CROSSFADE_MS)) as u16
            } else if let Some(value) = number.as_i64() {
                value.clamp(0, i64::from(MAX_CROSSFADE_MS)) as u16
            } else if let Some(value) = number.as_f64() {
                if value.is_finite() && value > 0.0 {
                    value.min(f64::from(MAX_CROSSFADE_MS)).trunc() as u16
                } else {
                    0
                }
            } else {
                Settings::default().crossfade_ms
            }
        }
        _ => Settings::default().crossfade_ms,
    })
}

fn sanitize_library(library: &mut Library) {
    sanitize_settings(&mut library.settings);

    let mut track_ids = HashSet::new();
    library.tracks.retain_mut(|track| {
        sanitize_track(track);
        track_ids.insert(track.id)
    });

    library.local_roots.retain_mut(|root| {
        trim_in_place(root);
        !root.is_empty()
    });
    let mut seen_roots = HashSet::new();
    library
        .local_roots
        .retain(|root| seen_roots.insert(root.clone()));

    let mut source_ids = HashSet::new();
    library.local_sources.retain_mut(|source| {
        trim_in_place(&mut source.path);
        trim_in_place(&mut source.provider_id);
        trim_in_place(&mut source.remote_id);
        if let Some(cover_path) = source.cover_path.as_mut() {
            trim_in_place(cover_path);
            if cover_path.is_empty() {
                source.cover_path = None;
            }
        }
        track_ids.contains(&source.track_id)
            && !source.path.is_empty()
            && source_ids.insert(source.track_id)
    });
    for source in &library.local_sources {
        if let Some(track) = library.tracks.iter_mut().find(|track| track.id == source.track_id) {
            track.local = true;
        }
    }
    let local_track_ids: HashSet<TrackId> = library
        .local_sources
        .iter()
        .map(|source| source.track_id)
        .collect();
    library.online_sources.retain_mut(|source| {
        trim_in_place(&mut source.provider_id);
        trim_in_place(&mut source.remote_id);
        track_ids.contains(&source.track_id)
            && !local_track_ids.contains(&source.track_id)
            && !source.provider_id.is_empty()
            && !source.remote_id.is_empty()
            && source.provider_id.len() <= 96
            && source.remote_id.len() <= 1024
            && !source.provider_id.chars().any(char::is_control)
            && !source.remote_id.chars().any(char::is_control)
    });
    let mut seen_online_sources = HashSet::new();
    library
        .online_sources
        .retain(|source| seen_online_sources.insert(source.track_id));

    library.ignored_local_tracks.retain_mut(|ignored| {
        trim_in_place(&mut ignored.path);
        !ignored.path.is_empty()
            && ignored.path.len() <= 2048
            && !ignored.path.chars().any(char::is_control)
    });
    let mut seen_ignored = HashSet::new();
    library.ignored_local_tracks.retain(|ignored| {
        seen_ignored.insert((ignored.path.to_ascii_lowercase(), ignored.start_ms))
    });
    library.ignored_local_tracks.truncate(4096);

    // Only tracks backed by a persisted local source can be local tracks.
    // This also migrates away the former bundled demo rows, which were saved
    // as `local: true` without any source entry.
    library
        .tracks
        .retain(|track| !track.local || source_ids.contains(&track.id));
    track_ids = library.tracks.iter().map(|track| track.id).collect();

    library
        .playlists
        .retain(|playlist| !LEGACY_DEMO_PLAYLIST_IDS.contains(&playlist.id.0.as_str()));
    let mut playlist_ids = HashSet::new();
    library.playlists.retain_mut(|playlist| {
        sanitize_playlist(playlist, &track_ids);
        !playlist.id.0.is_empty() && playlist_ids.insert(playlist.id.clone())
    });

    let mut recent_ids = HashSet::new();
    library
        .recent_ids
        .retain(|id| track_ids.contains(id) && recent_ids.insert(*id));
}

fn sanitize_track(track: &mut crate::Track) {
    trim_in_place(&mut track.title);
    trim_in_place(&mut track.artist);
    trim_in_place(&mut track.album);
    trim_in_place(&mut track.genre);

    for line in &mut track.lyrics {
        trim_in_place(&mut line.original);
        if let Some(translation) = line.translation.as_mut() {
            trim_in_place(translation);
            if translation.is_empty() {
                line.translation = None;
            }
        }
    }
}

fn sanitize_playlist(playlist: &mut crate::Playlist, track_ids: &HashSet<TrackId>) {
    trim_in_place(&mut playlist.id.0);
    trim_in_place(&mut playlist.name);
    trim_in_place(&mut playlist.description);
    trim_in_place(&mut playlist.curator);

    for tag in &mut playlist.tags {
        trim_in_place(tag);
    }
    playlist.tags.retain(|tag| !tag.is_empty());

    let mut seen_track_ids = HashSet::new();
    playlist
        .track_ids
        .retain(|id| track_ids.contains(id) && seen_track_ids.insert(*id));
}

fn sanitize_settings(settings: &mut Settings) {
    settings.interface_locale = settings
        .interface_locale
        .as_deref()
        .and_then(canonical_locale)
        .map(str::to_owned);
    settings.crossfade_ms = settings.crossfade_ms.min(MAX_CROSSFADE_MS);
    settings.online_cache_dir = settings
        .online_cache_dir
        .take()
        .map(|path| path.trim().to_owned())
        .filter(|path| {
            !path.is_empty() && path.len() <= 1024 && !path.chars().any(char::is_control)
        });
    let preferences = std::mem::take(&mut settings.provider_preferences);
    settings.provider_preferences = preferences
        .into_iter()
        .filter_map(|(provider_id, enabled)| {
            let trimmed = provider_id.trim();
            if trimmed.is_empty()
                || trimmed.len() > 96
                || trimmed.chars().any(char::is_control)
            {
                return None;
            }
            Some((trimmed.to_owned(), enabled))
        })
        .take(64)
        .collect();
}

fn canonical_locale(value: &str) -> Option<&'static str> {
    let normalized = value.trim().replace('_', "-").to_ascii_lowercase();
    match normalized.as_str() {
        "zh" | "zh-cn" | "zh-hans" | "zh-hans-cn" => Some("zh-Hans-CN"),
        "en" | "en-us" | "en-gb" => Some("en-US"),
        _ => None,
    }
}

fn sanitize_playback(playback: &mut PlaybackSession, library: &Library) {
    let original_queue = std::mem::take(&mut playback.queue);
    let original_len = original_queue.len();
    let original_index = playback.queue_index;
    let mut filtered_queue = Vec::with_capacity(original_queue.len());
    let mut retained_current_index = None;

    for (index, id) in original_queue.into_iter().enumerate() {
        if library.track(id).is_some() && library.is_track_visible(id) {
            if index == original_index {
                retained_current_index = Some(filtered_queue.len());
            }
            filtered_queue.push(id);
        }
    }

    playback.queue = filtered_queue;
    if playback.queue.len() != original_len {
        playback.shuffle_history.clear();
    } else {
        playback
            .shuffle_history
            .retain(|index| (*index as usize) < playback.queue.len());
    }
    playback.is_playing = false;

    if playback.queue.is_empty() {
        playback.queue_index = 0;
        playback.position_ms = 0;
        playback.context_playlist = None;
    } else if let Some(index) = retained_current_index {
        playback.queue_index = index;
        if let Some(track) = playback.current_id().and_then(|id| library.track(id)) {
            playback.position_ms = playback.position_ms.min(track.duration_ms);
        }
    } else {
        playback.queue_index = original_index.min(playback.queue.len() - 1);
        playback.position_ms = 0;
    }

    playback.volume = if playback.volume.is_finite() {
        playback.volume.clamp(0.0, 1.0)
    } else {
        PlaybackSession::default().volume
    };

    if playback
        .context_playlist
        .as_ref()
        .is_some_and(|id| !library.playlists.iter().any(|playlist| &playlist.id == id))
    {
        playback.context_playlist = None;
    }
}

fn trim_in_place(value: &mut String) {
    let trimmed = value.trim();
    if trimmed.len() != value.len() {
        let owned = trimmed.to_owned();
        *value = owned;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LocalSource, OnlineSource, Playlist, PlaylistId, RepeatMode, Track};

    fn track(id: u32, duration_ms: u32) -> Track {
        Track {
            id: TrackId(id),
            title: format!("Track {id}"),
            duration_ms,
            ..Track::default()
        }
    }

    fn playlist(id: &str, track_ids: Vec<TrackId>) -> Playlist {
        Playlist {
            id: PlaylistId(id.to_owned()),
            name: id.to_owned(),
            track_ids,
            ..Playlist::default()
        }
    }

    fn state_with_tracks(tracks: Vec<Track>) -> AppState {
        let mut state = AppState::default();
        state.library.tracks = tracks;
        state
    }

    fn state_with_playlist() -> AppState {
        let mut state = state_with_tracks(vec![track(1, 1_000), track(2, 2_000), track(3, 3_000)]);
        state.library.playlists = vec![playlist("mix-drive", vec![TrackId(2), TrackId(1)])];
        state.library.recent_ids = vec![TrackId(2), TrackId(1)];
        state.playback.set_queue(
            vec![TrackId(1), TrackId(2)],
            0,
            Some(PlaylistId("mix-drive".to_owned())),
        );
        state.playback.is_playing = true;
        state.playback.position_ms = 500;
        state
    }

    #[test]
    fn state_roundtrips_and_starts_paused() {
        let state = state_with_playlist();
        let persisted = PersistedState::from_state(&state);
        let json = persisted.to_json().expect("fixture state should serialize");
        assert!(json.contains("\"schema_version\":1"));

        let decoded = PersistedState::from_json(&json).expect("valid JSON should load");
        assert_eq!(decoded, persisted);

        let restored = restore_state(&json).expect("valid JSON should restore");
        assert_eq!(restored.library, state.library);
        assert_eq!(restored.route, state.route);
        assert_eq!(restored.selected_playlist, state.selected_playlist);
        assert_eq!(restored.playback.queue, state.playback.queue);
        assert_eq!(restored.playback.queue_index, state.playback.queue_index);
        assert_eq!(restored.playback.position_ms, state.playback.position_ms);
        assert_eq!(restored.playback.volume, state.playback.volume);
        assert_eq!(restored.playback.shuffle, state.playback.shuffle);
        assert_eq!(restored.playback.repeat, state.playback.repeat);
        assert_eq!(
            restored.playback.context_playlist,
            state.playback.context_playlist
        );
        assert!(!restored.playback.is_playing);
    }

    #[test]
    fn valid_non_default_settings_roundtrip() {
        let mut state = AppState::default();
        state.library.settings = Settings {
            theme: ThemeId::EditorialMono,
            interface_locale: Some("en-US".to_owned()),
            follow_system_locale: false,
            reduce_motion: true,
            crossfade_ms: 2_000,
            online_cache_dir: Some("D:/Music/X-MUSIC-Cache".to_owned()),
            provider_preferences: Default::default(),
        };
        state.route = Route::Settings;

        let json = PersistedState::from_state(&state)
            .to_json()
            .expect("settings should serialize");
        let restored = restore_state(&json).expect("settings should restore");
        assert_eq!(restored.library.settings, state.library.settings);
        assert_eq!(restored.route, Route::Settings);
    }

    #[test]
    fn provider_preferences_are_preserved_and_sanitized() {
        let mut state = AppState::default();
        state
            .library
            .settings
            .provider_preferences
            .insert(" local-demo ".to_owned(), true);
        state
            .library
            .settings
            .provider_preferences
            .insert("disabled-demo".to_owned(), false);
        for index in 0..80 {
            state
                .library
                .settings
                .provider_preferences
                .insert(format!("provider-{index:02}"), index % 2 == 0);
        }
        state
            .library
            .settings
            .provider_preferences
            .insert("   ".to_owned(), true);
        state
            .library
            .settings
            .provider_preferences
            .insert("bad\nkey".to_owned(), true);
        state
            .library
            .settings
            .provider_preferences
            .insert("x".repeat(97), true);

        let restored = sanitize_state(state);
        let preferences = &restored.library.settings.provider_preferences;
        assert_eq!(preferences.len(), 64);
        assert_eq!(preferences.get("local-demo"), Some(&true));
        assert_eq!(preferences.get("disabled-demo"), Some(&false));
        assert!(!preferences.contains_key("   "));
        assert!(!preferences.contains_key("bad\nkey"));
        assert!(!preferences.contains_key(&"x".repeat(97)));
    }

    #[test]
    fn unsupported_and_future_versions_are_rejected() {
        for version in [0_u32, 2, 99] {
            let json = format!("{{\"schema_version\":{version},\"state\":{{}}}}");
            let error =
                PersistedState::from_json(&json).expect_err("unsupported version must not load");
            assert!(matches!(
                error,
                PersistenceError::UnsupportedSchemaVersion { found, supported }
                    if found == version && supported == PERSISTED_STATE_SCHEMA_VERSION
            ));
            let error = restore_state(&json).expect_err("unsupported version must not restore");
            assert!(matches!(
                error,
                PersistenceError::UnsupportedSchemaVersion { found, .. } if found == version
            ));
        }

        let future_with_unknown_route =
            "{\"schema_version\":2,\"state\":{\"route\":\"SomeFutureRoute\"}}";
        let error = restore_state(future_with_unknown_route)
            .expect_err("future version must be rejected before state decoding");
        assert!(matches!(
            error,
            PersistenceError::UnsupportedSchemaVersion { found: 2, .. }
        ));

        let direct = PersistedState {
            schema_version: 7,
            state: AppState::default(),
        };
        assert!(matches!(
            direct.restore(),
            Err(PersistenceError::UnsupportedSchemaVersion { found: 7, .. })
        ));
    }

    #[test]
    fn empty_and_malformed_json_returns_errors() {
        for input in ["", "   ", "{", "not json", "[]", "null", "\"state\""] {
            let error = PersistedState::from_json(input).expect_err("invalid JSON must fail");
            assert!(
                matches!(error, PersistenceError::MalformedJson(_)),
                "unexpected error for {input:?}: {error}"
            );
            let error = restore_state(input).expect_err("invalid JSON must not restore");
            assert!(
                matches!(error, PersistenceError::MalformedJson(_)),
                "unexpected error for {input:?}: {error}"
            );
        }
    }

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let restored = restore_state("{\"schema_version\":1}").expect("version-only state loads");
        assert_eq!(restored, AppState::default());

        let partial = r#"{
            "state": {
                "library": {
                    "tracks": [{"id": 7, "title": "Partial"}],
                    "settings": {"theme": "UnknownTheme"}
                }
            }
        }"#;
        let restored = restore_state(partial).expect("partial state should load with defaults");
        assert_eq!(restored.library.tracks.len(), 1);
        assert_eq!(restored.library.tracks[0].id, TrackId(7));
        assert_eq!(restored.library.tracks[0].title, "Partial");
        assert_eq!(restored.library.tracks[0].duration_ms, 0);
        assert_eq!(restored.library.settings.theme, ThemeId::AuroraGlass);
        assert_eq!(restored.library.settings.interface_locale, None);
        assert_eq!(restored.playback, PlaybackSession::default());
        assert_eq!(restored.route, Route::Discover);
    }

    #[test]
    fn duplicate_track_ids_keep_first_occurrence_and_trim_text() {
        let first = Track {
            id: TrackId(1),
            title: "  First  ".to_owned(),
            artist: "  Artist ".to_owned(),
            album: " Album  ".to_owned(),
            genre: "  Ambient ".to_owned(),
            ..Track::default()
        };
        let duplicate = Track {
            id: TrackId(1),
            title: "Second".to_owned(),
            ..Track::default()
        };
        let other = track(2, 1_000);
        let state = state_with_tracks(vec![first, other.clone(), duplicate]);

        let sanitized = sanitize_state(state);
        let ids: Vec<TrackId> = sanitized.library.tracks.iter().map(|t| t.id).collect();
        assert_eq!(ids, vec![TrackId(1), TrackId(2)]);
        assert_eq!(sanitized.library.tracks[0].title, "First");
        assert_eq!(sanitized.library.tracks[0].artist, "Artist");
        assert_eq!(sanitized.library.tracks[0].album, "Album");
        assert_eq!(sanitized.library.tracks[0].genre, "Ambient");
        assert_eq!(sanitized.library.tracks[1], other);
    }

    #[test]
    fn playlists_drop_invalid_ids_duplicates_and_missing_tracks() {
        let mut state = state_with_tracks(vec![track(1, 1_000), track(2, 2_000)]);
        state.library.playlists = vec![
            playlist("   ", vec![TrackId(1)]),
            Playlist {
                id: PlaylistId(" mix ".to_owned()),
                name: "  Mix  ".to_owned(),
                description: "  Description ".to_owned(),
                curator: " Curator  ".to_owned(),
                track_ids: vec![TrackId(2), TrackId(99), TrackId(1), TrackId(2), TrackId(1)],
                tags: vec!["   ".to_owned(), " road ".to_owned(), "night".to_owned()],
                ..Playlist::default()
            },
            playlist("mix", vec![TrackId(1)]),
            playlist("empty", vec![TrackId(404)]),
        ];
        state.library.recent_ids =
            vec![TrackId(2), TrackId(99), TrackId(2), TrackId(1), TrackId(1)];

        let sanitized = sanitize_state(state);
        let playlists = &sanitized.library.playlists;
        assert_eq!(playlists.len(), 2);
        assert_eq!(playlists[0].id, PlaylistId("mix".to_owned()));
        assert_eq!(playlists[0].name, "Mix");
        assert_eq!(playlists[0].description, "Description");
        assert_eq!(playlists[0].curator, "Curator");
        assert_eq!(playlists[0].track_ids, vec![TrackId(2), TrackId(1)]);
        assert_eq!(playlists[0].tags, vec!["road", "night"]);
        assert_eq!(playlists[1].id, PlaylistId("empty".to_owned()));
        assert!(playlists[1].track_ids.is_empty());
        assert_eq!(sanitized.library.recent_ids, vec![TrackId(2), TrackId(1)]);
    }

    #[test]
    fn playback_queue_is_filtered_and_current_index_is_remapped() {
        let mut state = state_with_tracks(vec![track(1, 1_000), track(2, 2_000), track(3, 3_000)]);
        state.library.playlists = vec![playlist("mix", vec![TrackId(2)])];
        state.playback = PlaybackSession {
            queue: vec![
                TrackId(99),
                TrackId(1),
                TrackId(98),
                TrackId(2),
                TrackId(1),
                TrackId(3),
            ],
            queue_index: 3,
            is_playing: true,
            position_ms: 9_999,
            volume: 1.5,
            shuffle: true,
            repeat: RepeatMode::All,
            context_playlist: Some(PlaylistId("mix".to_owned())),
            ..PlaybackSession::default()
        };

        let sanitized = sanitize_state(state);
        let playback = &sanitized.playback;
        assert_eq!(
            playback.queue,
            vec![TrackId(1), TrackId(2), TrackId(1), TrackId(3)]
        );
        assert_eq!(playback.queue_index, 1);
        assert_eq!(playback.current_id(), Some(TrackId(2)));
        assert_eq!(playback.position_ms, 2_000);
        assert_eq!(playback.volume, 1.0);
        assert!(!playback.is_playing);
        assert!(playback.shuffle);
        assert_eq!(playback.repeat, RepeatMode::All);
        assert_eq!(
            playback.context_playlist,
            Some(PlaylistId("mix".to_owned()))
        );
    }

    #[test]
    fn playback_clears_invalid_context_and_clamps_volume() {
        let mut state = state_with_tracks(vec![track(1, 1_000)]);
        state.playback = PlaybackSession {
            queue: vec![TrackId(1)],
            queue_index: 0,
            is_playing: true,
            position_ms: 400,
            volume: -0.25,
            shuffle: true,
            repeat: RepeatMode::One,
            context_playlist: Some(PlaylistId("missing".to_owned())),
            ..PlaybackSession::default()
        };
        let sanitized = sanitize_state(state.clone());
        assert_eq!(sanitized.playback.volume, 0.0);
        assert_eq!(sanitized.playback.context_playlist, None);
        assert_eq!(sanitized.playback.position_ms, 400);
        assert!(sanitized.playback.shuffle);
        assert_eq!(sanitized.playback.repeat, RepeatMode::One);

        for volume in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            state.playback.volume = volume;
            let sanitized = sanitize_state(state.clone());
            assert_eq!(sanitized.playback.volume, PlaybackSession::default().volume);
        }
    }

    #[test]
    fn playback_handles_bad_queue_indices_and_removed_current_item() {
        let tracks = vec![track(1, 1_000), track(2, 2_000)];

        let mut out_of_range = state_with_tracks(tracks.clone());
        out_of_range.playback = PlaybackSession {
            queue: vec![TrackId(1), TrackId(2)],
            queue_index: 99,
            position_ms: 1_500,
            is_playing: true,
            ..PlaybackSession::default()
        };
        let sanitized = sanitize_state(out_of_range);
        assert_eq!(sanitized.playback.queue, vec![TrackId(1), TrackId(2)]);
        assert_eq!(sanitized.playback.queue_index, 1);
        assert_eq!(sanitized.playback.position_ms, 0);
        assert!(!sanitized.playback.is_playing);

        let mut removed_current = state_with_tracks(tracks.clone());
        removed_current.playback = PlaybackSession {
            queue: vec![TrackId(99), TrackId(1), TrackId(98), TrackId(2)],
            queue_index: 0,
            position_ms: 700,
            is_playing: true,
            ..PlaybackSession::default()
        };
        let sanitized = sanitize_state(removed_current);
        assert_eq!(sanitized.playback.queue, vec![TrackId(1), TrackId(2)]);
        assert_eq!(sanitized.playback.queue_index, 0);
        assert_eq!(sanitized.playback.current_id(), Some(TrackId(1)));
        assert_eq!(sanitized.playback.position_ms, 0);

        let mut no_tracks_left = state_with_tracks(tracks);
        no_tracks_left.playback = PlaybackSession {
            queue: vec![TrackId(99), TrackId(98)],
            queue_index: 7,
            position_ms: 2_000,
            is_playing: true,
            volume: 0.4,
            shuffle: true,
            repeat: RepeatMode::All,
            context_playlist: Some(PlaylistId("missing".to_owned())),
            ..PlaybackSession::default()
        };
        let sanitized = sanitize_state(no_tracks_left);
        assert!(sanitized.playback.queue.is_empty());
        assert_eq!(sanitized.playback.queue_index, 0);
        assert_eq!(sanitized.playback.current_id(), None);
        assert_eq!(sanitized.playback.position_ms, 0);
        assert_eq!(sanitized.playback.volume, 0.4);
        assert_eq!(sanitized.playback.context_playlist, None);
        assert!(sanitized.playback.shuffle);
        assert_eq!(sanitized.playback.repeat, RepeatMode::All);
    }

    #[test]
    fn empty_library_playback_has_no_current_track() {
        let mut state = AppState::default();
        state.playback = PlaybackSession {
            queue: vec![TrackId(1)],
            queue_index: 0,
            position_ms: 900,
            volume: 0.3,
            ..PlaybackSession::default()
        };
        let sanitized = sanitize_state(state);
        assert_eq!(sanitized.playback.current_id(), None);
        assert_eq!(sanitized.playback.queue_index, 0);
        assert_eq!(sanitized.playback.position_ms, 0);
        assert_eq!(sanitized.playback.volume, 0.3);
    }

    #[test]
    fn snapshot_remaps_queue_index_when_invalid_entries_are_removed() {
        let mut state = state_with_tracks(vec![track(1, 1_000), track(2, 2_000)]);
        state.playback = PlaybackSession {
            queue: vec![TrackId(99), TrackId(1), TrackId(2)],
            queue_index: 1,
            position_ms: 500,
            ..PlaybackSession::default()
        };
        let persisted = PersistedState::from_state(&state);
        assert_eq!(persisted.state.playback.queue, vec![TrackId(1), TrackId(2)]);
        assert_eq!(persisted.state.playback.queue_index, 0);
        let restored = persisted.restore().expect("restore snapshot");
        assert_eq!(restored.playback.queue_index, 0);
        assert_eq!(restored.playback.current_id(), Some(TrackId(1)));
        assert_eq!(restored.playback.position_ms, 500);
    }

    #[test]
    fn invalid_settings_restore_to_safe_defaults() {
        let json = r#"{
            "schema_version": 1,
            "state": {
                "library": {
                    "settings": {
                        "theme": "NotATheme",
                        "interface_locale": "fr-FR",
                        "crossfade_ms": 99999
                    }
                }
            }
        }"#;
        let restored = restore_state(json).expect("invalid setting values should be sanitized");
        let settings = &restored.library.settings;
        assert_eq!(settings.theme, ThemeId::AuroraGlass);
        assert_eq!(settings.interface_locale, None);
        assert_eq!(settings.crossfade_ms, MAX_CROSSFADE_MS);
        assert_eq!(settings.online_cache_dir, None);

        let wrong_types = r#"{
            "schema_version": 1,
            "state": {
                "library": {
                    "settings": {
                        "theme": 42,
                        "crossfade_ms": -50
                    }
                }
            }
        }"#;
        let restored = restore_state(wrong_types).expect("wrong setting types should not fail");
        assert_eq!(restored.library.settings.theme, ThemeId::AuroraGlass);
        assert_eq!(restored.library.settings.crossfade_ms, 0);

        let normalized = r#"{
            "schema_version": 1,
            "state": {
                "library": {
                    "settings": {
                        "theme": "neon-pulse",
                        "interface_locale": "en_gb",
                        "crossfade_ms": 3000
                    }
                }
            }
        }"#;
        let restored = restore_state(normalized).expect("recognized aliases should restore");
        assert_eq!(restored.library.settings.theme, ThemeId::NeonPulse);
        assert_eq!(
            restored
                .library
                .settings
                .interface_locale
                .as_deref(),
            Some("en-US")
        );
        assert_eq!(restored.library.settings.crossfade_ms, 3_000);

        let cache_dir = r#"{
            "schema_version": 1,
            "state": {
                "library": {
                    "settings": {
                        "online_cache_dir": "  D:/Cache/Online  "
                    }
                }
            }
        }"#;
        let restored = restore_state(cache_dir).expect("cache dir should restore");
        assert_eq!(
            restored.library.settings.online_cache_dir.as_deref(),
            Some("D:/Cache/Online")
        );
        let invalid_cache_dir = r#"{
            "schema_version": 1,
            "state": {
                "library": {
                    "settings": {
                        "online_cache_dir": "   "
                    }
                }
            }
        }"#;
        let restored = restore_state(invalid_cache_dir).expect("blank cache dir should sanitize");
        assert_eq!(restored.library.settings.online_cache_dir, None);
    }

    #[test]
    fn crossfade_out_of_range_is_clamped_in_rust_state() {
        let mut state = AppState::default();
        state.library.settings.crossfade_ms = u16::MAX;
        let sanitized = sanitize_state(state);
        assert_eq!(sanitized.library.settings.crossfade_ms, MAX_CROSSFADE_MS);
        let restored = restore_state(
            "{\"schema_version\":1,\"state\":{\"library\":{\"settings\":{\"crossfade_ms\":5000}}}}",
        )
        .expect("oversized crossfade should clamp");
        assert_eq!(restored.library.settings.crossfade_ms, MAX_CROSSFADE_MS);
    }

    #[test]
    fn local_sources_survive_roundtrip_and_invalid_entries_are_dropped() {
        let mut state = state_with_tracks(vec![track(1, 1_000), track(2, 1_000)]);
        state.library.local_roots = vec![
            " C:/Music ".to_owned(),
            "  ".to_owned(),
            "C:/Music".to_owned(),
        ];
        state.library.local_sources = vec![
            LocalSource {
                track_id: TrackId(1),
                path: " C:/Music/a.flac ".to_owned(),
                start_ms: 0,
                ..LocalSource::default()
            },
            LocalSource {
                track_id: TrackId(99),
                path: "C:/Music/missing.flac".to_owned(),
                start_ms: 0,
                ..LocalSource::default()
            },
            LocalSource {
                track_id: TrackId(2),
                path: "   ".to_owned(),
                start_ms: 0,
                ..LocalSource::default()
            },
        ];
        let json = PersistedState::from_state(&state)
            .to_json()
            .expect("local library should serialize");
        let restored = restore_state(&json).expect("local library should restore");
        assert_eq!(restored.library.local_roots, vec!["C:/Music".to_owned()]);
        assert_eq!(restored.library.local_sources.len(), 1);
        assert_eq!(
            restored.library.local_sources[0],
            LocalSource {
                track_id: TrackId(1),
                path: "C:/Music/a.flac".to_owned(),
                start_ms: 0,
                ..LocalSource::default()
            }
        );
        assert!(restored.library.track(TrackId(1)).unwrap().local);
        assert!(!restored.library.track(TrackId(2)).unwrap().local);
    }

    #[test]
    fn cached_online_sources_roundtrip_and_keep_metadata() {
        let mut state = state_with_tracks(vec![track(7, 180_000)]);
        state.library.local_sources = vec![LocalSource {
            track_id: TrackId(7),
            path: " C:/AppData/X-MUSIC/online/online-1234.mp3 ".to_owned(),
            start_ms: 0,
            cached: true,
            provider_id: " gd-studio ".to_owned(),
            remote_id: " remote-7 ".to_owned(),
            cover_path: Some(" C:/AppData/X-MUSIC/covers/cover-1.jpg ".to_owned()),
        }];
        let json = PersistedState::from_state(&state)
            .to_json()
            .expect("cached track should serialize");
        let restored = restore_state(&json).expect("cached track should restore");
        let source = restored
            .library
            .cached_online_source("gd-studio", "remote-7")
            .expect("cached source restored");
        assert_eq!(source.track_id, TrackId(7));
        assert_eq!(
            source.path,
            "C:/AppData/X-MUSIC/online/online-1234.mp3"
        );
        assert_eq!(
            source.cover_path.as_deref(),
            Some("C:/AppData/X-MUSIC/covers/cover-1.jpg")
        );
        assert!(restored.library.track(TrackId(7)).unwrap().local);
        assert!(restored.library.is_track_visible(TrackId(7)));
    }

    #[test]
    fn online_sources_roundtrip_trim_and_drop_invalid_entries() {
        let mut state = state_with_tracks(vec![track(1, 180_000), track(2, 180_000)]);
        state.library.online_sources = vec![
            OnlineSource {
                track_id: TrackId(1),
                provider_id: " community ".to_owned(),
                remote_id: " wy:123 ".to_owned(),
            },
            OnlineSource {
                track_id: TrackId(1),
                provider_id: "duplicate".to_owned(),
                remote_id: "remote".to_owned(),
            },
            OnlineSource {
                track_id: TrackId(2),
                provider_id: " ".to_owned(),
                remote_id: "remote".to_owned(),
            },
            OnlineSource {
                track_id: TrackId(99),
                provider_id: "community".to_owned(),
                remote_id: "missing".to_owned(),
            },
        ];
        let json = PersistedState::from_state(&state)
            .to_json()
            .expect("online sources should serialize");
        let restored = restore_state(&json).expect("online sources should restore");
        assert_eq!(
            restored.library.online_sources,
            vec![OnlineSource {
                track_id: TrackId(1),
                provider_id: "community".to_owned(),
                remote_id: "wy:123".to_owned(),
            }]
        );
    }

    #[test]
    fn navigation_history_is_cleared_and_selection_is_validated() {
        let mut state = state_with_playlist();
        state.navigate(Route::Library);
        state.open_playlist(PlaylistId("mix-drive".to_owned()));
        state.back();
        assert!(!state.history.is_empty());
        assert!(!state.forward_history.is_empty());
        let sanitized = sanitize_state(state);
        assert_eq!(sanitized.route, Route::Library);
        assert_eq!(sanitized.selected_playlist, None);
        assert!(sanitized.history.is_empty());
        assert!(sanitized.forward_history.is_empty());
        assert!(sanitized.history_selection.is_empty());
        assert!(sanitized.forward_selection.is_empty());

        let mut state = state_with_playlist();
        state.open_playlist(PlaylistId("mix-drive".to_owned()));
        let selected = state.selected_playlist.clone();
        let sanitized = sanitize_state(state);
        assert_eq!(sanitized.route, Route::Playlist);
        assert_eq!(sanitized.selected_playlist, selected);
        assert!(sanitized.history.is_empty());
        assert!(sanitized.forward_history.is_empty());
        assert!(sanitized.history_selection.is_empty());
        assert!(sanitized.forward_selection.is_empty());

        let mut invalid_selection = AppState::default();
        invalid_selection.route = Route::Playlist;
        invalid_selection.selected_playlist = Some(PlaylistId("missing".to_owned()));
        let sanitized = sanitize_state(invalid_selection);
        assert_eq!(sanitized.route, Route::Playlist);
        assert_eq!(sanitized.selected_playlist, None);

        let mut non_playlist_route = state_with_playlist();
        non_playlist_route.route = Route::Library;
        non_playlist_route.selected_playlist = Some(PlaylistId("mix-drive".to_owned()));
        let sanitized = sanitize_state(non_playlist_route);
        assert_eq!(sanitized.route, Route::Library);
        assert_eq!(sanitized.selected_playlist, None);
    }

    #[test]
    fn legacy_demo_rows_are_removed_on_restore() {
        let mut state = state_with_playlist();
        state.library.tracks.push(Track {
            id: TrackId(9),
            title: "Legacy demo".to_owned(),
            local: true,
            ..Track::default()
        });
        state.library.playlists.push(playlist("late-night", vec![TrackId(9)]));
        state.playback.queue = vec![TrackId(9), TrackId(1)];
        state.playback.queue_index = 0;

        let restored = PersistedState::from_state(&state)
            .restore()
            .expect("restore state");
        assert!(restored.library.track(TrackId(9)).is_none());
        assert!(restored.library.playlists.iter().all(|item| item.id.0 != "late-night"));
        assert!(!restored.playback.queue.contains(&TrackId(9)));
    }
}
