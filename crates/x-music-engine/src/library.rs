use std::collections::HashSet;
use std::fs;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::tag::{ItemKey, Tag};
use serde::{Deserialize, Serialize};
use symphonia::core::meta::{RawValue, StandardTag, StandardVisualKey, Tag as SymphoniaTag};
use walkdir::WalkDir;
use x_music_core::LyricLine;

use crate::error::{EngineError, Result};
use crate::lyrics::{self, ParsedLyrics};
use crate::media_probe;

pub const LIBRARY_SCHEMA_VERSION: u32 = 1;

/// Audio container formats understood by the scanner and decoder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaFormat {
    Flac,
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

impl MediaFormat {
    pub fn from_extension(extension: &str) -> Option<Self> {
        match extension.trim_start_matches('.').to_ascii_lowercase().as_str() {
            "flac" => Some(Self::Flac),
            "mp3" => Some(Self::Mp3),
            "mp1" => Some(Self::Mp1),
            "mp2" => Some(Self::Mp2),
            "opus" => Some(Self::Opus),
            "ape" => Some(Self::Ape),
            "wv" => Some(Self::WavPack),
            "mpc" | "mp+" | "mpp" => Some(Self::Musepack),
            "mka" | "mkv" | "webm" => Some(Self::Matroska),
            "wav" | "wave" => Some(Self::Wav),
            "ogg" | "oga" => Some(Self::Ogg),
            "aac" => Some(Self::Aac),
            "m4a" | "mp4" => Some(Self::M4a),
            "aiff" | "aif" => Some(Self::Aiff),
            "caf" => Some(Self::Caf),
            _ => None,
        }
    }

    pub fn from_path(path: &Path) -> Option<Self> {
        path.extension()
            .and_then(|ext| ext.to_str())
            .and_then(Self::from_extension)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Flac => "flac",
            Self::Mp3 => "mp3",
            Self::Mp1 => "mp1",
            Self::Mp2 => "mp2",
            Self::Opus => "opus",
            Self::Ape => "ape",
            Self::WavPack => "wavpack",
            Self::Musepack => "musepack",
            Self::Matroska => "matroska",
            Self::Wav => "wav",
            Self::Ogg => "ogg",
            Self::Aac => "aac",
            Self::M4a => "m4a",
            Self::Aiff => "aiff",
            Self::Caf => "caf",
        }
    }
}

/// Embedded cover art extracted from tags.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverArt {
    pub mime: String,
    pub data: Vec<u8>,
}

/// Where the lyrics attached to a track came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LyricsSource {
    #[default]
    None,
    SidecarLrc,
    SidecarTxt,
    Embedded,
}

/// Lyrics attached to a scanned track.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackLyrics {
    pub synced: Vec<LyricLine>,
    pub unsynced: Option<String>,
    pub source: LyricsSource,
}

impl TrackLyrics {
    pub fn is_empty(&self) -> bool {
        self.synced.is_empty() && self.unsynced.is_none()
    }

    fn from_parsed(mut parsed: ParsedLyrics, source_hint: LyricsSource) -> Self {
        let source = if !parsed.synced.is_empty() {
            source_hint
        } else if parsed.unsynced.is_some() {
            if source_hint == LyricsSource::Embedded {
                LyricsSource::Embedded
            } else {
                LyricsSource::SidecarTxt
            }
        } else {
            LyricsSource::None
        };
        let unsynced = parsed.unsynced.take();
        Self {
            synced: parsed.synced,
            unsynced,
            source,
        }
    }
}

/// A local audio file with metadata, cover and lyrics.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryTrack {
    /// Stable, deterministic identifier derived from the canonical file path.
    pub id: String,
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub duration_ms: u64,
    /// Offset of this logical track inside `path` (CUE sheet splits).
    #[serde(default)]
    pub source_start_ms: u64,
    pub format: MediaFormat,
    pub bit_depth: Option<u16>,
    pub sample_rate_hz: Option<u32>,
    pub bitrate_kbps: Option<u32>,
    pub channels: Option<u16>,
    pub year: Option<u32>,
    pub genre: Option<String>,
    /// Cover bytes are intentionally not persisted in library snapshots; they
    /// are re-extracted when the library is rescanned.
    #[serde(skip)]
    pub cover: Option<CoverArt>,
    pub lyrics: TrackLyrics,
    pub file_size: u64,
    pub file_modified_ms: Option<u64>,
}

impl LibraryTrack {
    pub fn duration_secs(&self) -> u64 {
        self.duration_ms / 1000
    }

    /// Combined lowercase text used by search.
    fn search_text(&self) -> String {
        let file_name = self
            .path
            .file_name()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default();
        format!(
            "{} {} {} {} {} {} {}",
            self.title,
            self.artist,
            self.album,
            self.album_artist.as_deref().unwrap_or(""),
            self.genre.as_deref().unwrap_or(""),
            file_name,
            self.format.as_str()
        )
        .to_lowercase()
    }
}

/// Options controlling recursive scanning.
#[derive(Clone, Debug)]
pub struct ScanOptions {
    pub read_cover: bool,
    pub read_lyrics: bool,
    pub follow_links: bool,
    pub max_depth: Option<usize>,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            read_cover: true,
            read_lyrics: true,
            follow_links: false,
            max_depth: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanIssue {
    pub path: PathBuf,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScanProgress {
    pub scanned_files: usize,
    pub skipped_files: usize,
}

#[derive(Clone, Debug, Default)]
pub struct ScanReport {
    pub tracks: Vec<LibraryTrack>,
    pub issues: Vec<ScanIssue>,
    /// Number of supported audio files inspected.
    pub scanned_files: usize,
    /// Number of regular files skipped because their format is unsupported or
    /// they are hidden.
    pub skipped_files: usize,
    pub elapsed_ms: u64,
    /// True when a caller-supplied cancellation flag stopped the scan early.
    pub cancelled: bool,
}

impl ScanReport {
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }
}

/// In-memory local music library with optional JSON persistence.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Library {
    #[serde(default = "default_schema_version")]
    schema_version: u32,
    #[serde(default)]
    roots: Vec<PathBuf>,
    #[serde(default)]
    tracks: Vec<LibraryTrack>,
}

fn default_schema_version() -> u32 {
    LIBRARY_SCHEMA_VERSION
}

impl Default for Library {
    fn default() -> Self {
        Self {
            schema_version: LIBRARY_SCHEMA_VERSION,
            roots: Vec::new(),
            tracks: Vec::new(),
        }
    }
}

impl Library {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    pub fn tracks(&self) -> &[LibraryTrack] {
        &self.tracks
    }

    pub fn track(&self, id: &str) -> Option<&LibraryTrack> {
        self.tracks.iter().find(|track| track.id == id)
    }

    pub fn track_by_path(&self, path: &Path) -> Option<&LibraryTrack> {
        let key = normalized_path(path);
        self.tracks
            .iter()
            .find(|track| normalized_path(&track.path) == key)
    }

    /// Scan a folder (or a single audio file) without mutating a library.
    pub fn scan_folder(root: &Path, options: &ScanOptions) -> ScanReport {
        let mut report = scan_paths(std::slice::from_ref(&root.to_path_buf()), options);
        report.tracks.sort_by(|a, b| a.id.cmp(&b.id));
        report
    }

    /// Scan one root and merge the result into this library. Tracks that were
    /// previously under the same root are replaced; other roots are untouched.
    pub fn scan_into(&mut self, root: &Path, options: &ScanOptions) -> ScanReport {
        let root_path = normalized_path(root);
        let mut report = scan_paths(std::slice::from_ref(&root_path), options);

        self.tracks
            .retain(|track| !path_under(&normalized_path(&track.path), &root_path));

        for track in &report.tracks {
            if let Some(existing) = self.tracks.iter_mut().find(|t| t.id == track.id) {
                *existing = track.clone();
            } else {
                self.tracks.push(track.clone());
            }
        }
        if !self.roots.iter().any(|r| normalized_path(r) == root_path) {
            self.roots.push(root_path);
        }
        self.sort();
        report.tracks = self.tracks.clone();
        report
    }

    /// Convenience: add a root and scan it.
    pub fn add_root(&mut self, root: &Path, options: &ScanOptions) -> ScanReport {
        self.scan_into(root, options)
    }

    /// Rescan all configured roots and replace the track list.
    pub fn refresh(&mut self, options: &ScanOptions) -> ScanReport {
        let report = scan_paths(&self.roots, options);
        self.tracks = report.tracks.clone();
        self.sort();
        report
    }

    /// Remove a root and every track whose path lies inside it.
    pub fn remove_root(&mut self, root: &Path) -> bool {
        let root_path = normalized_path(root);
        let before = self.tracks.len() + self.roots.len();
        self.tracks
            .retain(|track| !path_under(&normalized_path(&track.path), &root_path));
        self.roots
            .retain(|configured| normalized_path(configured) != root_path);
        before != self.tracks.len() + self.roots.len()
    }

    /// Drop tracks whose files no longer exist on disk.
    pub fn remove_missing(&mut self) -> usize {
        let before = self.tracks.len();
        self.tracks.retain(|track| track.path.is_file());
        before - self.tracks.len()
    }

    /// Case-insensitive, whitespace-separated AND search over title, artist,
    /// album, album artist, genre, filename and format.
    pub fn search(&self, query: &str) -> Vec<&LibraryTrack> {
        let tokens: Vec<String> = query
            .split_whitespace()
            .map(|token| token.to_lowercase())
            .collect();
        if tokens.is_empty() {
            return Vec::new();
        }
        self.tracks
            .iter()
            .filter(|track| {
                let haystack = track.search_text();
                tokens.iter().all(|token| haystack.contains(token.as_str()))
            })
            .collect()
    }

    /// Sort by artist, album, disc, track number, title and path.
    pub fn sort(&mut self) {
        self.tracks.sort_by(|a, b| {
            (
                a.artist.to_lowercase(),
                a.album.to_lowercase(),
                a.disc_number.unwrap_or(0),
                a.track_number.unwrap_or(0),
                a.title.to_lowercase(),
                a.path.to_string_lossy().to_lowercase(),
            )
                .cmp(&(
                    b.artist.to_lowercase(),
                    b.album.to_lowercase(),
                    b.disc_number.unwrap_or(0),
                    b.track_number.unwrap_or(0),
                    b.title.to_lowercase(),
                    b.path.to_string_lossy().to_lowercase(),
                ))
        });
    }

    /// Save the library snapshot as JSON using an atomic replace.
    pub fn save(&self, path: &Path) -> Result<()> {
        if self.schema_version != LIBRARY_SCHEMA_VERSION {
            return Err(EngineError::Library(format!(
                "unsupported library schema version {}",
                self.schema_version
            )));
        }
        let bytes = serde_json::to_vec_pretty(self)?;
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let temp = temp_sibling(path);
        fs::write(&temp, &bytes)?;
        if let Err(error) = fs::rename(&temp, path) {
            let _ = fs::remove_file(&temp);
            return Err(EngineError::Io(error));
        }
        Ok(())
    }

    /// Load a previously saved snapshot.
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = fs::read(path)?;
        let library: Self = serde_json::from_slice(&bytes)?;
        if library.schema_version != LIBRARY_SCHEMA_VERSION {
            return Err(EngineError::Library(format!(
                "unsupported library schema version {}",
                library.schema_version
            )));
        }
        Ok(library)
    }
}

/// Inspect one supported audio file.
pub fn inspect_audio_file(path: &Path, options: &ScanOptions) -> Result<LibraryTrack> {
    let format = MediaFormat::from_path(path)
        .ok_or_else(|| EngineError::Metadata(format!("unsupported audio format: {}", path.display())))?;

    let file_metadata = fs::metadata(path)?;
    let file_size = file_metadata.len();
    let file_modified_ms = file_metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64);

    if format == MediaFormat::Ape {
        return inspect_ape_file(path, options, file_size, file_modified_ms);
    }
    if format == MediaFormat::Matroska {
        return inspect_matroska_file(path, options, file_size, file_modified_ms);
    }

    let fallback_container = matches!(format, MediaFormat::Opus | MediaFormat::Caf | MediaFormat::M4a);
    let tagged = match Probe::open(path).and_then(|probe| probe.read()) {
        Ok(tagged) => tagged,
        Err(error) if fallback_container => {
            let info = crate::playback::probe_symphonia_info(path).map_err(|probe_error| {
                EngineError::Metadata(format!(
                    "{}: {error}; fallback probe failed: {probe_error}",
                    path.display()
                ))
            })?;
            let (fallback_artist, fallback_title) = filename_fallback(path);
            let lyrics = if options.read_lyrics {
                match lyrics::load_sidecar_lyrics(path) {
                    Ok(Some(parsed)) if !parsed.is_empty() => {
                        TrackLyrics::from_parsed(parsed, LyricsSource::SidecarLrc)
                    }
                    _ => TrackLyrics::default(),
                }
            } else {
                TrackLyrics::default()
            };
            let normalized = normalized_path(path);
            let id = stable_track_id(&normalized);
            return Ok(LibraryTrack {
                id,
                path: normalized,
                title: fallback_title,
                artist: fallback_artist.unwrap_or_default(),
                album: String::new(),
                album_artist: None,
                track_number: None,
                disc_number: None,
                duration_ms: info.duration_ms,
                source_start_ms: 0,
                format,
                bit_depth: None,
                sample_rate_hz: (info.sample_rate > 0).then_some(info.sample_rate),
                bitrate_kbps: None,
                channels: (info.channels > 0).then_some(info.channels),
                year: None,
                genre: None,
                cover: None,
                lyrics,
                file_size,
                file_modified_ms,
            });
        }
        Err(error) => {
            return Err(EngineError::Metadata(format!(
                "{}: {error}",
                path.display()
            )));
        }
    };

    let properties = tagged.properties();
    let mut duration_ms = properties.duration().as_millis() as u64;
    let mut sample_rate_hz = properties.sample_rate();
    let bit_depth = properties.bit_depth().map(u16::from);
    let bitrate_kbps = properties
        .audio_bitrate()
        .or_else(|| properties.overall_bitrate());
    let mut channels = properties.channels().map(u16::from);

    if format == MediaFormat::WavPack {
        if let Ok(info) = crate::playback::probe_audio_stream_info(path) {
            if info.duration_ms > 0 {
                duration_ms = info.duration_ms;
            }
            if info.sample_rate > 0 {
                sample_rate_hz = Some(info.sample_rate);
            }
            if info.channels > 0 {
                channels = Some(info.channels);
            }
        }
    } else if fallback_container
        && (duration_ms == 0
            || sample_rate_hz.unwrap_or(0) == 0
            || channels.unwrap_or(0) == 0)
        && let Ok(info) = crate::playback::probe_symphonia_info(path)
    {
        if duration_ms == 0 && info.duration_ms > 0 {
            duration_ms = info.duration_ms;
        }
        if sample_rate_hz.unwrap_or(0) == 0 && info.sample_rate > 0 {
            sample_rate_hz = Some(info.sample_rate);
        }
        if channels.unwrap_or(0) == 0 && info.channels > 0 {
            channels = Some(info.channels);
        }
    }

    let tags = tagged.tags();
    let (fallback_artist, fallback_title) = filename_fallback(path);

    let title = item_string(tags, &ItemKey::TrackTitle).unwrap_or(fallback_title);
    let artist = item_string(tags, &ItemKey::TrackArtist)
        .or(fallback_artist)
        .unwrap_or_default();
    let album = item_string(tags, &ItemKey::AlbumTitle).unwrap_or_default();
    let album_artist = item_string(tags, &ItemKey::AlbumArtist);
    let genre = item_string(tags, &ItemKey::Genre);
    let year = item_string(tags, &ItemKey::Year)
        .as_deref()
        .and_then(parse_year);
    let track_number = item_string(tags, &ItemKey::TrackNumber)
        .as_deref()
        .and_then(parse_index);
    let disc_number = item_string(tags, &ItemKey::DiscNumber)
        .as_deref()
        .and_then(parse_index);

    let cover = if options.read_cover {
        extract_cover(tags)
    } else {
        None
    };

    let lyrics = if options.read_lyrics {
        load_track_lyrics(path, tags)
    } else {
        TrackLyrics::default()
    };

    let normalized = normalized_path(path);
    let id = stable_track_id(&normalized);

    Ok(LibraryTrack {
        id,
        path: normalized,
        title,
        artist,
        album,
        album_artist,
        track_number,
        disc_number,
        duration_ms,
        source_start_ms: 0,
        format,
        bit_depth,
        sample_rate_hz,
        bitrate_kbps,
        channels,
        year,
        genre,
        cover,
        lyrics,
        file_size,
        file_modified_ms,
    })
}

fn inspect_matroska_file(
    path: &Path,
    options: &ScanOptions,
    file_size: u64,
    file_modified_ms: Option<u64>,
) -> Result<LibraryTrack> {
    let mut format = media_probe::open_symphonia_format(path)?;
    let track_info = media_probe::inspect_symphonia_track(format.as_ref())?;

    let mut title: Option<String> = None;
    let mut artist: Option<String> = None;
    let mut album: Option<String> = None;
    let mut album_artist: Option<String> = None;
    let mut genre: Option<String> = None;
    let mut year: Option<u32> = None;
    let mut track_number: Option<u32> = None;
    let mut disc_number: Option<u32> = None;
    let mut embedded_lyrics: Option<String> = None;
    let mut cover: Option<CoverArt> = None;

    {
        let metadata = format.metadata();
        if let Some(revision) = metadata.current() {
            let audio_track_id = u64::from(track_info.track_id);
            let mut tags: Vec<&SymphoniaTag> = Vec::new();
            for per_track in &revision.per_track {
                if per_track.track_id == audio_track_id {
                    tags.extend(per_track.metadata.tags.iter());
                }
            }
            tags.extend(revision.media.tags.iter());
            for tag in tags {
                if let Some(std_tag) = &tag.std {
                    match std_tag {
                        StandardTag::TrackTitle(value)
                        | StandardTag::CollectionTitle(value)
                        | StandardTag::MovieTitle(value) => {
                            let value = value.trim();
                            if !value.is_empty() {
                                title.get_or_insert_with(|| value.to_owned());
                            }
                        }
                        StandardTag::Artist(value) => {
                            let value = value.trim();
                            if !value.is_empty() {
                                artist.get_or_insert_with(|| value.to_owned());
                            }
                        }
                        StandardTag::AlbumArtist(value) => {
                            let value = value.trim();
                            if !value.is_empty() {
                                album_artist.get_or_insert_with(|| value.to_owned());
                            }
                        }
                        StandardTag::Album(value) => {
                            let value = value.trim();
                            if !value.is_empty() {
                                album.get_or_insert_with(|| value.to_owned());
                            }
                        }
                        StandardTag::Genre(value) => {
                            let value = value.trim();
                            if !value.is_empty() {
                                genre.get_or_insert_with(|| value.to_owned());
                            }
                        }
                        StandardTag::RecordingYear(value)
                        | StandardTag::ReleaseYear(value)
                        | StandardTag::OriginalReleaseYear(value) => {
                            year.get_or_insert(u32::from(*value));
                        }
                        StandardTag::TrackNumber(value) => {
                            if let Ok(value) = u32::try_from(*value) {
                                track_number.get_or_insert(value);
                            }
                        }
                        StandardTag::DiscNumber(value) => {
                            if let Ok(value) = u32::try_from(*value) {
                                disc_number.get_or_insert(value);
                            }
                        }
                        StandardTag::Lyrics(value) => {
                            embedded_lyrics.get_or_insert_with(|| value.to_string());
                        }
                        _ => {}
                    }
                } else if let RawValue::String(value) = &tag.raw.value {
                    let key = tag
                        .raw
                        .key
                        .rsplit_once('@')
                        .map(|(_, key)| key)
                        .unwrap_or(tag.raw.key.as_str())
                        .to_ascii_uppercase();
                    let value = value.trim();
                    if value.is_empty() {
                        continue;
                    }
                    match key.as_str() {
                        "TITLE" => {
                            title.get_or_insert_with(|| value.to_owned());
                        }
                        "ARTIST" => {
                            artist.get_or_insert_with(|| value.to_owned());
                        }
                        "ALBUM" => {
                            album.get_or_insert_with(|| value.to_owned());
                        }
                        "ALBUM_ARTIST" | "ALBUMARTIST" => {
                            album_artist.get_or_insert_with(|| value.to_owned());
                        }
                        "GENRE" => {
                            genre.get_or_insert_with(|| value.to_owned());
                        }
                        "DATE" | "YEAR" | "DATE_RELEASED" | "DATE_RECORDED" => {
                            if year.is_none() {
                                year = parse_year(value);
                            }
                        }
                        "TRACKNUMBER" | "TRACK" => {
                            if track_number.is_none() {
                                track_number = parse_index(value);
                            }
                        }
                        "DISC" | "DISCNUMBER" => {
                            if disc_number.is_none() {
                                disc_number = parse_index(value);
                            }
                        }
                        "LYRICS" => {
                            embedded_lyrics.get_or_insert_with(|| value.to_owned());
                        }
                        _ => {}
                    }
                }
            }
            if options.read_cover {
                let mut visuals = Vec::new();
                for per_track in &revision.per_track {
                    if per_track.track_id == audio_track_id {
                        visuals.extend(per_track.metadata.visuals.iter());
                    }
                }
                visuals.extend(revision.media.visuals.iter());
                if let Some(visual) = visuals
                    .iter()
                    .find(|visual| visual.usage == Some(StandardVisualKey::FrontCover))
                    .or_else(|| visuals.first())
                {
                    let mime = visual
                        .media_type
                        .as_deref()
                        .filter(|mime| !mime.trim().is_empty())
                        .map(str::to_owned)
                        .unwrap_or_else(|| sniff_image_mime(&visual.data).to_owned());
                    cover = Some(CoverArt {
                        mime,
                        data: visual.data.to_vec(),
                    });
                }
            }
        }
    }

    let (fallback_artist, fallback_title) = filename_fallback(path);
    let title = title.unwrap_or(fallback_title);
    let artist = artist.or(fallback_artist).unwrap_or_default();
    let album = album.unwrap_or_default();
    let lyrics = if options.read_lyrics {
        match lyrics::load_sidecar_lyrics(path) {
            Ok(Some(parsed)) if !parsed.is_empty() => {
                TrackLyrics::from_parsed(parsed, LyricsSource::SidecarLrc)
            }
            _ => embedded_lyrics
                .as_deref()
                .map(lyrics::parse_lyrics_text)
                .filter(|parsed| !parsed.is_empty())
                .map(|parsed| TrackLyrics::from_parsed(parsed, LyricsSource::Embedded))
                .unwrap_or_default(),
        }
    } else {
        TrackLyrics::default()
    };

    let duration_ms = track_info.duration_ms.unwrap_or(0);
    let sample_rate_hz = track_info.codec_params.sample_rate;
    let bit_depth = track_info
        .codec_params
        .bits_per_sample
        .map(|bits| bits.min(u32::from(u16::MAX)) as u16);
    let channels = track_info
        .codec_params
        .channels
        .as_ref()
        .map(|channels| channels.count().min(usize::from(u16::MAX)) as u16);
    let bitrate_kbps = (duration_ms > 0).then(|| {
        file_size
            .saturating_mul(8)
            .checked_div(duration_ms)
            .unwrap_or(0)
            .min(u64::from(u32::MAX)) as u32
    });
    let normalized = normalized_path(path);
    let id = stable_track_id(&normalized);

    Ok(LibraryTrack {
        id,
        path: normalized,
        title,
        artist,
        album,
        album_artist,
        track_number,
        disc_number,
        duration_ms,
        source_start_ms: 0,
        format: MediaFormat::Matroska,
        bit_depth,
        sample_rate_hz,
        bitrate_kbps,
        channels,
        year,
        genre,
        cover,
        lyrics,
        file_size,
        file_modified_ms,
    })
}

fn inspect_ape_file(
    path: &Path,
    options: &ScanOptions,
    file_size: u64,
    file_modified_ms: Option<u64>,
) -> Result<LibraryTrack> {
    let file = File::open(path)?;
    let mut decoder = ape_decoder::ApeDecoder::new(BufReader::new(file))
        .map_err(|error| EngineError::Metadata(format!("{}: {error}", path.display())))?;
    let info = decoder.info().clone();
    let tag = decoder.read_tag().ok().flatten();

    let (fallback_artist, fallback_title) = filename_fallback(path);
    let title = tag
        .as_ref()
        .and_then(|tag| tag.title())
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(str::to_owned)
        .unwrap_or(fallback_title);
    let artist = tag
        .as_ref()
        .and_then(|tag| tag.artist())
        .map(str::trim)
        .filter(|artist| !artist.is_empty())
        .map(str::to_owned)
        .or(fallback_artist)
        .unwrap_or_default();
    let album = tag
        .as_ref()
        .and_then(|tag| tag.album())
        .map(str::trim)
        .unwrap_or_default()
        .to_owned();
    let genre = tag
        .as_ref()
        .and_then(|tag| tag.genre())
        .map(str::trim)
        .filter(|genre| !genre.is_empty())
        .map(str::to_owned);
    let year = tag
        .as_ref()
        .and_then(|tag| tag.year())
        .and_then(parse_year);
    let track_number = tag
        .as_ref()
        .and_then(|tag| tag.track())
        .and_then(parse_index);
    let lyrics = if options.read_lyrics {
        load_track_lyrics(path, &[])
    } else {
        TrackLyrics::default()
    };
    let normalized = normalized_path(path);
    let id = stable_track_id(&normalized);

    Ok(LibraryTrack {
        id,
        path: normalized,
        title,
        artist,
        album,
        album_artist: None,
        track_number,
        disc_number: None,
        duration_ms: info.duration_ms,
        source_start_ms: 0,
        format: MediaFormat::Ape,
        bit_depth: Some(info.bits_per_sample),
        sample_rate_hz: Some(info.sample_rate),
        bitrate_kbps: Some(info.average_bitrate_kbps),
        channels: Some(info.channels),
        year,
        genre,
        cover: None,
        lyrics,
        file_size,
        file_modified_ms,
    })
}

#[derive(Clone, Debug)]
struct CueTrackSpec {
    number: u32,
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    start_ms: u64,
    file: Option<String>,
}

#[derive(Clone, Debug)]
struct CueSheet {
    title: Option<String>,
    performer: Option<String>,
    tracks: Vec<CueTrackSpec>,
}

/// Whether an audio file is expanded from a sibling `.cue` sheet (a CUE
/// whole-disc image). Such images are shared by multiple logical tracks and
/// are not deleted through individual track deletion.
pub fn audio_file_has_cue_tracks(path: &Path) -> bool {
    !find_cue_tracks_for_audio(path).is_empty()
}

/// Inspect an audio file and expand sibling CUE tracks when the file is a
/// whole-disc image referenced by a `.cue` sheet.
pub fn inspect_scanned_audio_file(path: &Path, options: &ScanOptions) -> Result<Vec<LibraryTrack>> {
    let base = inspect_audio_file(path, options)?;
    let cue_tracks = find_cue_tracks_for_audio(path);
    if cue_tracks.is_empty() {
        return Ok(vec![base]);
    }

    let mut expanded = Vec::with_capacity(cue_tracks.len());
    for (index, cue) in cue_tracks.iter().enumerate() {
        let start_ms = cue.start_ms.min(base.duration_ms);
        let end_ms = cue_tracks
            .get(index + 1)
            .map(|next| next.start_ms)
            .unwrap_or(base.duration_ms)
            .min(base.duration_ms);
        if end_ms <= start_ms {
            continue;
        }
        let mut track = base.clone();
        track.id = format!("{}:{start_ms}", base.id);
        track.title = cue
            .title
            .clone()
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| {
                if base.title.trim().is_empty() {
                    format!("Track {:02}", cue.number)
                } else {
                    format!("{} {:02}", base.title.trim(), cue.number)
                }
            });
        track.artist = cue
            .artist
            .clone()
            .or_else(|| {
                (!base.artist.trim().is_empty()).then(|| base.artist.trim().to_owned())
            })
            .unwrap_or_default();
        track.album = cue
            .album
            .clone()
            .or_else(|| (!base.album.trim().is_empty()).then(|| base.album.trim().to_owned()))
            .unwrap_or_default();
        track.track_number = (cue.number > 0).then_some(cue.number);
        track.duration_ms = end_ms - start_ms;
        track.source_start_ms = start_ms;
        track.lyrics = TrackLyrics::default();
        expanded.push(track);
    }

    if expanded.is_empty() {
        Ok(vec![base])
    } else {
        Ok(expanded)
    }
}

fn find_cue_tracks_for_audio(path: &Path) -> Vec<CueTrackSpec> {
    let Some(dir) = path.parent() else {
        return Vec::new();
    };
    let Some(audio_name) = path.file_name().and_then(|name| name.to_str()) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut cue_paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|candidate| {
            candidate
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("cue"))
        })
        .collect();
    cue_paths.sort();

    for cue_path in cue_paths {
        let Ok(bytes) = fs::read(&cue_path) else {
            continue;
        };
        let text = lyrics::decode_lyrics_bytes(&bytes);
        let Some(sheet) = parse_cue_sheet(&text) else {
            continue;
        };
        let mut tracks = Vec::new();
        for mut track in sheet.tracks {
            let matches_audio = track
                .file
                .as_deref()
                .map(|file| {
                    Path::new(file)
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.eq_ignore_ascii_case(audio_name))
                })
                .unwrap_or(true);
            if !matches_audio {
                continue;
            }
            if track.artist.is_none() {
                track.artist = sheet.performer.clone();
            }
            if track.album.is_none() {
                track.album = sheet.title.clone();
            }
            tracks.push(track);
        }
        if !tracks.is_empty() {
            tracks.sort_by_key(|track| track.start_ms);
            return tracks;
        }
    }
    Vec::new()
}

fn parse_cue_sheet(text: &str) -> Option<CueSheet> {
    let mut title: Option<String> = None;
    let mut performer: Option<String> = None;
    let mut current_file: Option<String> = None;
    let mut tracks: Vec<CueTrackSpec> = Vec::new();
    let mut current_track: Option<CueTrackSpec> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.to_ascii_uppercase().starts_with("REM ") {
            continue;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let Some(key) = parts.next() else {
            continue;
        };
        let value = parts.next().unwrap_or("").trim();
        match key.to_ascii_uppercase().as_str() {
            "FILE" => {
                current_file = parse_cue_quoted(value);
            }
            "TRACK" => {
                if let Some(track) = current_track.take() {
                    tracks.push(track);
                }
                let number = value
                    .split_whitespace()
                    .next()
                    .and_then(|number| number.parse::<u32>().ok())
                    .unwrap_or(0);
                current_track = Some(CueTrackSpec {
                    number,
                    title: None,
                    artist: None,
                    album: None,
                    start_ms: 0,
                    file: current_file.clone(),
                });
            }
            "TITLE" => {
                let Some(value) = parse_cue_quoted(value) else {
                    continue;
                };
                if let Some(track) = current_track.as_mut() {
                    track.title = Some(value);
                } else {
                    title = Some(value);
                }
            }
            "PERFORMER" => {
                let Some(value) = parse_cue_quoted(value) else {
                    continue;
                };
                if let Some(track) = current_track.as_mut() {
                    track.artist = Some(value);
                } else {
                    performer = Some(value);
                }
            }
            "INDEX" => {
                let mut tokens = value.split_whitespace();
                let index = tokens.next().unwrap_or("");
                if index != "01" {
                    continue;
                }
                if let Some(track) = current_track.as_mut()
                    && let Some(ms) = tokens.next().and_then(parse_cue_timestamp)
                {
                    track.start_ms = ms;
                }
            }
            _ => {}
        }
    }
    if let Some(track) = current_track.take() {
        tracks.push(track);
    }
    tracks.retain(|track| track.file.is_some() || track.start_ms > 0 || track.title.is_some());
    (!tracks.is_empty()).then_some(CueSheet {
        title,
        performer,
        tracks,
    })
}

fn parse_cue_quoted(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        let end = rest.find('"')?;
        let text = rest[..end].trim();
        return (!text.is_empty()).then(|| text.to_owned());
    }
    let token = trimmed.split_whitespace().next()?.trim();
    (!token.is_empty()).then(|| token.to_owned())
}

fn parse_cue_timestamp(value: &str) -> Option<u64> {
    let mut parts = value.trim().split(':');
    let minutes = parts.next()?.parse::<u64>().ok()?;
    let seconds = parts.next()?.parse::<u64>().ok()?;
    let frames = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if seconds >= 60 || frames >= 75 || parts.next().is_some() {
        return None;
    }
    Some((minutes * 60 + seconds) * 1000 + frames * 1000 / 75)
}

/// Scan multiple roots. Missing roots and unreadable files are reported as
/// issues without aborting the scan.
pub fn scan_roots(roots: &[PathBuf], options: &ScanOptions) -> ScanReport {
    scan_roots_controlled(roots, options, None, |_| {})
}

/// Scan roots with cooperative cancellation and progress callbacks.
///
/// The callback receives throttled progress updates while scanning. If
/// `cancelled` becomes true, the scan stops at the next file boundary and
/// returns a partial report with `cancelled = true`.
pub fn scan_roots_controlled(
    roots: &[PathBuf],
    options: &ScanOptions,
    cancelled: Option<&AtomicBool>,
    mut on_progress: impl FnMut(ScanProgress),
) -> ScanReport {
    scan_paths_with(roots, options, cancelled, &mut on_progress)
}

fn scan_paths(roots: &[PathBuf], options: &ScanOptions) -> ScanReport {
    scan_paths_with(roots, options, None, &mut |_| {})
}

fn scan_paths_with(
    roots: &[PathBuf],
    options: &ScanOptions,
    cancelled: Option<&AtomicBool>,
    on_progress: &mut dyn FnMut(ScanProgress),
) -> ScanReport {
    let started = Instant::now();
    let mut tracks = Vec::new();
    let mut issues = Vec::new();
    let mut scanned_files = 0usize;
    let mut skipped_files = 0usize;
    let mut cancelled_scan = false;
    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut seen_files: HashSet<PathBuf> = HashSet::new();
    let mut last_emit = Instant::now();
    let mut last_emitted_total = 0usize;

    let mut emit_progress = |scanned: usize, skipped: usize, force: bool| {
        let total = scanned + skipped;
        if force
            || total.saturating_sub(last_emitted_total) >= 16
            || last_emit.elapsed() >= Duration::from_millis(120)
        {
            last_emitted_total = total;
            last_emit = Instant::now();
            on_progress(ScanProgress {
                scanned_files: scanned,
                skipped_files: skipped,
            });
        }
    };

    'roots: for root in roots {
        if cancelled.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            cancelled_scan = true;
            break 'roots;
        }
        let root = PathBuf::from(root);
        if !root.exists() {
            issues.push(ScanIssue {
                path: root,
                message: "path does not exist".to_owned(),
            });
            continue;
        }

        let is_file = root.is_file();
        if is_file {
            let normalized = normalized_path(&root);
            if !seen_files.insert(normalized.clone()) {
                continue;
            }
            if MediaFormat::from_path(&normalized).is_none() {
                skipped_files += 1;
                emit_progress(scanned_files, skipped_files, false);
                continue;
            }
            scanned_files += 1;
            emit_progress(scanned_files, skipped_files, false);
            match inspect_scanned_audio_file(&normalized, options) {
                Ok(scanned_tracks) => {
                    for track in scanned_tracks {
                        if seen_ids.insert(track.id.clone()) {
                            tracks.push(track);
                        }
                    }
                }
                Err(error) => issues.push(ScanIssue {
                    path: normalized,
                    message: error.to_string(),
                }),
            }
            continue;
        }

        let mut walker = WalkDir::new(&root);
        if let Some(depth) = options.max_depth {
            walker = walker.max_depth(depth);
        }
        walker = walker.follow_links(options.follow_links);

        for entry in walker.into_iter().filter_entry(|entry| {
            if entry.depth() == 0 {
                return true;
            }
            !is_hidden_name(entry.file_name())
        }) {
            if cancelled.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
                cancelled_scan = true;
                break 'roots;
            }
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    let path = error
                        .path()
                        .map(Path::to_path_buf)
                        .unwrap_or_else(|| root.clone());
                    issues.push(ScanIssue {
                        path,
                        message: error.to_string(),
                    });
                    continue;
                }
            };

            if !entry.file_type().is_file() {
                continue;
            }
            let normalized = normalized_path(entry.path());
            if !seen_files.insert(normalized.clone()) {
                continue;
            }
            if MediaFormat::from_path(&normalized).is_none() {
                skipped_files += 1;
                emit_progress(scanned_files, skipped_files, false);
                continue;
            }
            scanned_files += 1;
            emit_progress(scanned_files, skipped_files, false);
            match inspect_scanned_audio_file(&normalized, options) {
                Ok(scanned_tracks) => {
                    for track in scanned_tracks {
                        if seen_ids.insert(track.id.clone()) {
                            tracks.push(track);
                        }
                    }
                }
                Err(error) => issues.push(ScanIssue {
                    path: normalized,
                    message: error.to_string(),
                }),
            }
        }
    }

    emit_progress(scanned_files, skipped_files, true);

    if !cancelled_scan {
        tracks.sort_by(|a, b| {
            (
                a.artist.to_lowercase(),
                a.album.to_lowercase(),
                a.disc_number.unwrap_or(0),
                a.track_number.unwrap_or(0),
                a.title.to_lowercase(),
                a.path.to_string_lossy().to_lowercase(),
            )
                .cmp(&(
                    b.artist.to_lowercase(),
                    b.album.to_lowercase(),
                    b.disc_number.unwrap_or(0),
                    b.track_number.unwrap_or(0),
                    b.title.to_lowercase(),
                    b.path.to_string_lossy().to_lowercase(),
                ))
        });
    }

    ScanReport {
        tracks,
        issues,
        scanned_files,
        skipped_files,
        elapsed_ms: started.elapsed().as_millis() as u64,
        cancelled: cancelled_scan,
    }
}

fn load_track_lyrics(path: &Path, tags: &[Tag]) -> TrackLyrics {
    match lyrics::load_sidecar_lyrics(path) {
        Ok(Some(parsed)) => {
            if !parsed.is_empty() {
                return TrackLyrics::from_parsed(parsed, LyricsSource::SidecarLrc);
            }
        }
        Ok(None) | Err(_) => {}
    }

    if let Some(embedded) = item_string(tags, &ItemKey::Lyrics) {
        let parsed = lyrics::parse_lyrics_text(&embedded);
        if !parsed.is_empty() {
            return TrackLyrics::from_parsed(parsed, LyricsSource::Embedded);
        }
    }

    TrackLyrics::default()
}

fn extract_cover(tags: &[Tag]) -> Option<CoverArt> {
    let pictures: Vec<_> = tags.iter().flat_map(|tag| tag.pictures().iter()).collect();
    let picture = pictures
        .iter()
        .find(|picture| picture.pic_type() == PictureType::CoverFront)
        .or_else(|| pictures.first())?;
    let mime = picture
        .mime_type()
        .map(|mime| mime.as_str().to_owned())
        .unwrap_or_else(|| sniff_image_mime(picture.data()).to_owned());
    Some(CoverArt {
        mime,
        data: picture.data().to_vec(),
    })
}

fn sniff_image_mime(data: &[u8]) -> &'static str {
    if data.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if data.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else if data.starts_with(b"GIF8") {
        "image/gif"
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else {
        "application/octet-stream"
    }
}

fn item_string(tags: &[Tag], key: &ItemKey) -> Option<String> {
    tags.iter().find_map(|tag| {
        tag.get_string(key)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    })
}

fn parse_year(value: &str) -> Option<u32> {
    let digits: String = value
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take(4)
        .collect();
    if digits.len() == 4 {
        digits.parse().ok()
    } else {
        None
    }
}

fn parse_index(value: &str) -> Option<u32> {
    value
        .split(['/', '-'])
        .next()
        .map(str::trim)
        .and_then(|part| part.parse::<u32>().ok())
}

fn filename_fallback(path: &Path) -> (Option<String>, String) {
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().trim().to_owned())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "Untitled".to_owned());
    if let Some((left, right)) = stem.split_once(" - ") {
        let left = left.trim();
        let right = right.trim();
        if !left.is_empty() && !right.is_empty() {
            return (Some(left.to_owned()), right.to_owned());
        }
    }
    (None, stem)
}

fn is_hidden_name(name: &std::ffi::OsStr) -> bool {
    name.to_string_lossy().starts_with('.')
}

fn normalized_path(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    absolute.canonicalize().unwrap_or(absolute)
}

fn path_under(candidate: &Path, root: &Path) -> bool {
    candidate == root || candidate.starts_with(root)
}

fn stable_track_id(normalized_path: &Path) -> String {
    let text = normalized_path.to_string_lossy();
    let text: std::borrow::Cow<'_, str> = if cfg!(windows) {
        std::borrow::Cow::Owned(text.to_lowercase())
    } else {
        text
    };
    // FNV-1a 64-bit: deterministic and dependency-free.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("local-{hash:016x}")
}

fn temp_sibling(path: &Path) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "library.json".to_owned());
    let temp_name = format!(".{name}.{}.{stamp}.tmp", std::process::id());
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(temp_name),
        _ => PathBuf::from(temp_name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "x_music_engine_{label}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Write a minimal PCM16 WAV file containing a sine tone.
    pub(crate) fn write_test_wav(
        path: &Path,
        seconds: f32,
        sample_rate: u32,
        channels: u16,
    ) {
        let frames = (sample_rate as f32 * seconds).round() as usize;
        let sample_count = frames * channels as usize;
        let mut data = Vec::with_capacity(sample_count * 2);
        for frame in 0..frames {
            let t = frame as f32 / sample_rate as f32;
            let value = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.25;
            let pcm = (value * i16::MAX as f32) as i16;
            for _ in 0..channels {
                data.extend_from_slice(&pcm.to_le_bytes());
            }
        }
        let data_len = data.len() as u32;
        let mut bytes = Vec::with_capacity(44 + data.len());
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * channels as u32 * 2).to_le_bytes());
        bytes.extend_from_slice(&(channels * 2).to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        bytes.extend_from_slice(&data);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn inspects_wav_fallback_metadata_and_sidecar_lyrics() {
        let dir = unique_temp_dir("inspect");
        let wav = dir.join("Artist - Song.wav");
        write_test_wav(&wav, 0.25, 44_100, 2);
        fs::write(
            dir.join("Artist - Song.lrc"),
            "[00:00.10]First line\n[00:00.10]第一行\n",
        )
        .unwrap();

        let track = inspect_audio_file(&wav, &ScanOptions::default()).unwrap();
        assert_eq!(track.title, "Song");
        assert_eq!(track.artist, "Artist");
        assert_eq!(track.format, MediaFormat::Wav);
        assert_eq!(track.sample_rate_hz, Some(44_100));
        assert_eq!(track.bit_depth, Some(16));
        assert_eq!(track.channels, Some(2));
        assert!((track.duration_ms as i64 - 250).abs() <= 50);
        assert_eq!(track.lyrics.source, LyricsSource::SidecarLrc);
        assert_eq!(track.lyrics.synced.len(), 1);
        assert_eq!(track.lyrics.synced[0].original, "First line");
        assert_eq!(
            track.lyrics.synced[0].translation.as_deref(),
            Some("第一行")
        );
        assert!(track.id.starts_with("local-"));
        assert!(track.cover.is_none());

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn scans_recursively_dedupes_and_reports_bad_files() {
        let dir = unique_temp_dir("scan");
        let nested = dir.join("nested");
        let wav_a = dir.join("A.wav");
        let wav_b = nested.join("B.wav");
        write_test_wav(&wav_a, 0.1, 8_000, 1);
        write_test_wav(&wav_b, 0.1, 8_000, 1);
        fs::write(dir.join("notes.txt"), "not audio").unwrap();
        fs::write(nested.join("broken.mp3"), b"not really an mp3").unwrap();
        fs::write(dir.join(".hidden.wav"), b"hidden").unwrap();

        let roots = vec![dir.clone(), nested.clone()];
        let report = scan_roots(&roots, &ScanOptions::default());
        assert_eq!(report.tracks.len(), 2);
        assert_eq!(report.scanned_files, 3);
        assert_eq!(report.skipped_files, 1);
        assert_eq!(report.issues.len(), 1);
        assert!(report.issues[0].path.ends_with("broken.mp3"));
        // Overlapping roots must not duplicate tracks.
        let ids: HashSet<&str> = report.tracks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids.len(), 2);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn library_search_add_remove_and_roundtrip() {
        let dir = unique_temp_dir("library");
        let first = dir.join("root_one");
        let second = dir.join("root_two");
        write_test_wav(&first.join("Alpha Artist - Night Drive.wav"), 0.05, 8_000, 1);
        write_test_wav(&second.join("Beta Artist - Morning Light.wav"), 0.05, 8_000, 1);

        let mut library = Library::new();
        let report = library.add_root(&first, &ScanOptions::default());
        assert_eq!(report.tracks.len(), 1);
        assert_eq!(library.roots().len(), 1);

        library.add_root(&second, &ScanOptions::default());
        assert_eq!(library.tracks().len(), 2);
        assert_eq!(library.roots().len(), 2);

        let hits = library.search("night alpha");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Night Drive");
        assert_eq!(library.search("   ").len(), 0);

        let json_path = dir.join("state").join("library.json");
        library.save(&json_path).unwrap();
        let loaded = Library::load(&json_path).unwrap();
        assert_eq!(loaded.tracks().len(), 2);
        assert_eq!(loaded.roots().len(), 2);

        fs::remove_file(second.join("Beta Artist - Morning Light.wav")).unwrap();
        let mut loaded = loaded;
        assert_eq!(loaded.remove_missing(), 1);
        assert_eq!(loaded.tracks().len(), 1);
        assert!(loaded.remove_root(&first));
        assert_eq!(loaded.tracks().len(), 0);
        assert_eq!(loaded.roots().len(), 1);

        // Verify rescan keeps the remaining root.
        let refreshed = loaded.refresh(&ScanOptions::default());
        assert_eq!(refreshed.tracks.len(), 0);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn rejects_unsupported_format_and_unknown_schema() {
        let dir = unique_temp_dir("reject");
        let file = dir.join("plain.txt");
        fs::write(&file, b"nope").unwrap();
        let error = inspect_audio_file(&file, &ScanOptions::default()).unwrap_err();
        assert!(matches!(error, EngineError::Metadata(_)));

        let state = dir.join("library.json");
        fs::write(&state, r#"{"schema_version": 99, "roots": [], "tracks": []}"#).unwrap();
        let error = Library::load(&state).unwrap_err();
        assert!(matches!(error, EngineError::Library(_)));

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn reports_progress_and_honors_cancellation() {
        let dir = unique_temp_dir("progress");
        for index in 0..20 {
            write_test_wav(&dir.join(format!("Track {index:02}.wav")), 0.01, 8_000, 1);
        }

        let mut updates = Vec::new();
        let report = scan_roots_controlled(
            std::slice::from_ref(&dir),
            &ScanOptions::default(),
            None,
            |progress| updates.push(progress),
        );
        assert_eq!(report.tracks.len(), 20);
        assert!(!report.cancelled);
        assert!(!updates.is_empty(), "scan should emit throttled progress");
        let last = updates.last().expect("final progress callback");
        assert_eq!(last.scanned_files, 20);
        assert_eq!(last.skipped_files, 0);

        let cancelled = AtomicBool::new(true);
        let report = scan_roots_controlled(
            std::slice::from_ref(&dir),
            &ScanOptions::default(),
            Some(&cancelled),
            |_| {},
        );
        assert!(report.cancelled);
        assert!(report.tracks.is_empty());

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn media_format_maps_extensions_case_insensitively() {
        assert_eq!(MediaFormat::from_extension("FLAC"), Some(MediaFormat::Flac));
        assert_eq!(MediaFormat::from_path(Path::new("a/b.M4A")), Some(MediaFormat::M4a));
        assert_eq!(MediaFormat::from_extension("opus"), Some(MediaFormat::Opus));
        assert_eq!(MediaFormat::from_extension("OPUS"), Some(MediaFormat::Opus));
        assert_eq!(MediaFormat::from_extension("wv"), Some(MediaFormat::WavPack));
        assert_eq!(MediaFormat::from_extension("mpc"), Some(MediaFormat::Musepack));
        assert_eq!(MediaFormat::from_extension("mp+"), Some(MediaFormat::Musepack));
        assert_eq!(MediaFormat::from_extension("mka"), Some(MediaFormat::Matroska));
        assert_eq!(MediaFormat::from_extension("mkv"), Some(MediaFormat::Matroska));
        assert_eq!(MediaFormat::from_path(Path::new("a/b.WebM")), Some(MediaFormat::Matroska));
        assert_eq!(MediaFormat::from_extension("mp1"), Some(MediaFormat::Mp1));
        assert_eq!(MediaFormat::from_extension("mp2"), Some(MediaFormat::Mp2));
        assert_eq!(MediaFormat::from_extension("ape"), Some(MediaFormat::Ape));
    }

    #[test]
    fn cue_sheet_expands_audio_image_into_individual_tracks() {
        let dir = unique_temp_dir("cue-expand");
        let image = dir.join("CDImage.wav");
        write_test_wav(&image, 1.0, 8_000, 1);
        fs::write(
            dir.join("CDImage.cue"),
            "PERFORMER \"Album Artist\"\r\n\
             TITLE \"Album Title\"\r\n\
             FILE \"CDImage.wav\" WAVE\r\n\
               TRACK 01 AUDIO\r\n\
                 TITLE \"First Song\"\r\n\
                 PERFORMER \"Singer A\"\r\n\
                 INDEX 01 00:00:00\r\n\
               TRACK 02 AUDIO\r\n\
                 TITLE \"Second Song\"\r\n\
                 INDEX 01 00:00:37\r\n",
        )
        .unwrap();
        assert!(audio_file_has_cue_tracks(&image));

        let report = scan_roots(&[dir.clone()], &ScanOptions::default());
        assert!(report.issues.is_empty(), "issues: {:?}", report.issues);
        assert_eq!(report.tracks.len(), 2);
        let first = report
            .tracks
            .iter()
            .find(|track| track.title == "First Song")
            .expect("first cue track");
        let second = report
            .tracks
            .iter()
            .find(|track| track.title == "Second Song")
            .expect("second cue track");
        assert_eq!(first.title, "First Song");
        assert_eq!(first.artist, "Singer A");
        assert_eq!(first.album, "Album Title");
        assert_eq!(first.source_start_ms, 0);
        assert!(first.duration_ms.abs_diff(493) <= 2);
        assert_eq!(second.title, "Second Song");
        assert_eq!(second.artist, "Album Artist");
        assert_eq!(second.album, "Album Title");
        assert_eq!(second.track_number, Some(2));
        assert_eq!(second.source_start_ms, 493);
        assert!(second.duration_ms.abs_diff(507) <= 2);
        assert_eq!(first.path, second.path);
        assert_ne!(first.id, second.id);

        let rescan = scan_roots(&[dir.clone()], &ScanOptions::default());
        assert_eq!(
            rescan
                .tracks
                .iter()
                .find(|track| track.title == "First Song")
                .map(|track| track.id.as_str()),
            Some(first.id.as_str())
        );
        assert_eq!(
            rescan
                .tracks
                .iter()
                .find(|track| track.title == "Second Song")
                .map(|track| track.id.as_str()),
            Some(second.id.as_str())
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn cue_sheet_supports_gb18030_and_multiple_files() {
        let dir = unique_temp_dir("cue-gb18030");
        write_test_wav(&dir.join("Disc1.wav"), 0.5, 8_000, 1);
        write_test_wav(&dir.join("Disc2.wav"), 0.5, 8_000, 1);
        let cue = "PERFORMER \"歌手\"\r\n\
                   FILE \"Disc1.wav\" WAVE\r\n\
                     TRACK 01 AUDIO\r\n\
                       TITLE \"第一首\"\r\n\
                       INDEX 01 00:00:00\r\n\
                   FILE \"Disc2.wav\" WAVE\r\n\
                     TRACK 02 AUDIO\r\n\
                       TITLE \"第二首\"\r\n\
                       INDEX 01 00:00:00\r\n";
        let (encoded, _, _) = encoding_rs::GB18030.encode(cue);
        fs::write(dir.join("album.cue"), encoded.as_ref()).unwrap();

        let report = scan_roots(&[dir.clone()], &ScanOptions::default());
        assert!(report.issues.is_empty(), "issues: {:?}", report.issues);
        assert_eq!(report.tracks.len(), 2);
        let first = report
            .tracks
            .iter()
            .find(|track| track.path.ends_with("Disc1.wav"))
            .expect("Disc1 track");
        let second = report
            .tracks
            .iter()
            .find(|track| track.path.ends_with("Disc2.wav"))
            .expect("Disc2 track");
        assert_eq!(first.title, "第一首");
        assert_eq!(first.artist, "歌手");
        assert_eq!(second.title, "第二首");
        assert_eq!(second.artist, "歌手");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn cue_timestamp_parses_frames_and_rejects_invalid_values() {
        assert_eq!(parse_cue_timestamp("00:00:00"), Some(0));
        assert_eq!(parse_cue_timestamp("01:02:37"), Some(62_493));
        assert_eq!(parse_cue_timestamp("00:00:75"), None);
        assert_eq!(parse_cue_timestamp("00:60:00"), None);
        assert_eq!(parse_cue_timestamp("bad"), None);
    }
}
