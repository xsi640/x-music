use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::tag::{ItemKey, Tag};
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;
use x_music_core::LyricLine;

use crate::error::{EngineError, Result};
use crate::lyrics::{self, ParsedLyrics};

pub const LIBRARY_SCHEMA_VERSION: u32 = 1;

/// Audio container formats understood by the scanner and decoder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaFormat {
    Flac,
    Mp3,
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

    let tagged = Probe::open(path)
        .and_then(|probe| probe.read())
        .map_err(|error| EngineError::Metadata(format!("{}: {error}", path.display())))?;

    let properties = tagged.properties();
    let duration_ms = properties.duration().as_millis() as u64;
    let sample_rate_hz = properties.sample_rate();
    let bit_depth = properties.bit_depth().map(u16::from);
    let bitrate_kbps = properties
        .audio_bitrate()
        .or_else(|| properties.overall_bitrate());
    let channels = properties.channels().map(u16::from);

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
            match inspect_audio_file(&normalized, options) {
                Ok(track) => {
                    if seen_ids.insert(track.id.clone()) {
                        tracks.push(track);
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
            match inspect_audio_file(&normalized, options) {
                Ok(track) => {
                    if seen_ids.insert(track.id.clone()) {
                        tracks.push(track);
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
        assert_eq!(MediaFormat::from_extension("opus"), None);
    }
}
