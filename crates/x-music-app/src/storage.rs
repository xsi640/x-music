use std::{
    ffi::{OsStr, OsString},
    fmt,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use x_music_core::{AppState, PersistedState, PersistenceError, restore_state};

pub const AUTOSAVE_INTERVAL_MS: u32 = 1_000;
pub const AUTOSAVE_RETRY_MS: u32 = 5_000;
const APP_DIR_NAME: &str = "X-MUSIC";
const STATE_FILE_NAME: &str = "state.json";
const UNIQUE_FILE_ATTEMPTS: u8 = 128;
static NEXT_TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadStatus {
    Loaded,
    FirstRun,
    RestoredDefaults,
    ReadFailed,
    UnsupportedVersion,
}

#[derive(Debug)]
pub struct LoadResult {
    pub state: AppState,
    pub path: PathBuf,
    pub saved_json: Option<String>,
    pub status: LoadStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoSaveOutcome {
    Idle,
    Saved,
    Failed,
}

#[derive(Debug)]
pub enum StorageError {
    Io(io::Error),
    InvalidState(PersistenceError),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "state I/O failed: {error}"),
            Self::InvalidState(error) => write!(f, "state serialization failed: {error}"),
        }
    }
}

impl std::error::Error for StorageError {}

pub fn default_state_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata)
                .join(APP_DIR_NAME)
                .join(STATE_FILE_NAME);
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join(APP_DIR_NAME)
                .join(STATE_FILE_NAME);
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(data_home) = std::env::var_os("XDG_DATA_HOME") {
            if !data_home.is_empty() {
                return PathBuf::from(data_home)
                    .join(APP_DIR_NAME)
                    .join(STATE_FILE_NAME);
            }
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join(APP_DIR_NAME)
                .join(STATE_FILE_NAME);
        }
    }
    PathBuf::from(STATE_FILE_NAME)
}

/// Directory used to cache extracted cover art images for local tracks.
pub fn default_cover_cache_dir() -> PathBuf {
    let state_path = default_state_path();
    state_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.join("covers"))
        .unwrap_or_else(|| PathBuf::from("covers"))
}

/// Directory used to cache downloaded online audio before playback.
pub fn default_online_cache_dir() -> PathBuf {
    let state_path = default_state_path();
    state_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.join("online"))
        .unwrap_or_else(|| PathBuf::from("online"))
}

/// Directory used to cache lyrics matched online for local tracks.
pub fn default_lyrics_cache_dir() -> PathBuf {
    let state_path = default_state_path();
    state_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.join("lyrics"))
        .unwrap_or_else(|| PathBuf::from("lyrics"))
}

fn lyrics_cache_hash(audio_path: &Path, start_ms: u32) -> u64 {
    let path = std::path::absolute(audio_path).unwrap_or_else(|_| audio_path.to_path_buf());
    let mut path_text = path.to_string_lossy().into_owned();
    if cfg!(windows) {
        path_text = path_text.to_lowercase();
    }
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in b"x-music-lyrics\0"
        .iter()
        .copied()
        .chain(path_text.bytes())
        .chain(std::iter::once(0))
        .chain(start_ms.to_le_bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn cached_lyrics_path_in(
    cache_dir: &Path,
    audio_path: &Path,
    start_ms: u32,
    translation: bool,
) -> PathBuf {
    let hash = lyrics_cache_hash(audio_path, start_ms);
    let suffix = if translation { ".trans.lrc" } else { ".lrc" };
    cache_dir.join(format!("lyrics-{hash:016x}{suffix}"))
}

/// Load cached online lyrics for a local track, if present.
pub fn load_cached_lyrics(audio_path: &Path, start_ms: u32) -> Option<(String, Option<String>)> {
    load_cached_lyrics_in(&default_lyrics_cache_dir(), audio_path, start_ms)
}

fn load_cached_lyrics_in(
    cache_dir: &Path,
    audio_path: &Path,
    start_ms: u32,
) -> Option<(String, Option<String>)> {
    let original =
        fs::read_to_string(cached_lyrics_path_in(cache_dir, audio_path, start_ms, false)).ok()?;
    if original.trim().is_empty() {
        return None;
    }
    let translation =
        fs::read_to_string(cached_lyrics_path_in(cache_dir, audio_path, start_ms, true))
            .ok()
            .filter(|text| !text.trim().is_empty());
    Some((original, translation))
}

/// Persist lyrics fetched online for a local track so subsequent scans and
/// launches can reuse them without another request.
pub fn save_cached_lyrics(
    audio_path: &Path,
    start_ms: u32,
    lyric: &str,
    translation: Option<&str>,
) -> io::Result<()> {
    save_cached_lyrics_in(
        &default_lyrics_cache_dir(),
        audio_path,
        start_ms,
        lyric,
        translation,
    )
}

fn save_cached_lyrics_in(
    cache_dir: &Path,
    audio_path: &Path,
    start_ms: u32,
    lyric: &str,
    translation: Option<&str>,
) -> io::Result<()> {
    let lyric = lyric.trim();
    if lyric.is_empty() {
        return Ok(());
    }
    write_snapshot(
        &cached_lyrics_path_in(cache_dir, audio_path, start_ms, false),
        lyric,
    )?;
    let translation_path = cached_lyrics_path_in(cache_dir, audio_path, start_ms, true);
    match translation.map(str::trim).filter(|text| !text.is_empty()) {
        Some(translation) => write_snapshot(&translation_path, translation)?,
        None => {
            if translation_path.exists() {
                let _ = retry_transient_file_lock(|| fs::remove_file(&translation_path));
            }
        }
    }
    Ok(())
}

/// Resolve the configured online cache directory, falling back to the
/// default location when no custom directory has been saved.
pub fn online_cache_dir(configured: Option<&str>) -> PathBuf {
    configured
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(default_online_cache_dir)
}

/// Stable cache path for an online track. The key intentionally excludes the
/// runtime `TrackId` so the same provider/remote track keeps hitting the same
/// local file across restarts and library rescans.
#[cfg(test)]
pub fn online_cache_path(cache_dir: &Path, provider_id: &str, remote_id: &str) -> PathBuf {
    online_cache_path_with_extension(cache_dir, provider_id, remote_id, "mp3")
}

pub fn online_cache_path_with_extension(
    cache_dir: &Path,
    provider_id: &str,
    remote_id: &str,
    extension: &str,
) -> PathBuf {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in b"x-music-online:320k:"
        .iter()
        .copied()
        .chain(provider_id.bytes())
        .chain(std::iter::once(0))
        .chain(remote_id.bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let extension = extension
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    let extension = if extension.is_empty() {
        "mp3"
    } else {
        extension.as_str()
    };
    cache_dir.join(format!("online-{hash:016x}.{extension}"))
}

/// Previous cache naming scheme, derived from the 32-bit online track id.
/// Kept as a read-only fallback so files downloaded before the stable cache
/// key migration are reused without touching the network again.
fn legacy_online_cache_path(cache_dir: &Path, provider_id: &str, remote_id: &str) -> PathBuf {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in format!("online:{provider_id}:{remote_id}").bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    let track_id = (hash as u32).max(1);
    cache_dir.join(format!("online-{track_id:08x}.mp3"))
}

/// Return an existing cache file for this online track, preferring the stable
/// path and falling back to a legacy cache entry when present.
pub fn existing_online_cache_path(
    cache_dir: &Path,
    provider_id: &str,
    remote_id: &str,
) -> Option<PathBuf> {
    for extension in [
        "mp3", "flac", "m4a", "aac", "ogg", "opus", "wav", "wv", "mpc", "mka", "mp1", "mp2",
    ] {
        let stable =
            online_cache_path_with_extension(cache_dir, provider_id, remote_id, extension);
        if stable.is_file() {
            return Some(stable);
        }
    }
    let legacy = legacy_online_cache_path(cache_dir, provider_id, remote_id);
    legacy.is_file().then_some(legacy)
}

fn is_online_cache_file(name: &OsStr) -> bool {
    let Some(name) = name.to_str() else {
        return false;
    };
    let Some(rest) = name.strip_prefix("online-") else {
        return false;
    };
    let stem = rest.split('.').next().unwrap_or(rest);
    (stem.len() == 8 || stem.len() == 16)
        && stem.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Sum the X-MUSIC-owned cache files in `cache_dir` without touching unrelated
/// files that may share a user-selected directory.
pub fn online_cache_size(cache_dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(cache_dir) else {
        return 0;
    };
    let mut total = 0_u64;
    for entry in entries.flatten() {
        if !is_online_cache_file(&entry.file_name()) {
            continue;
        }
        if let Ok(metadata) = entry.metadata()
            && metadata.is_file()
        {
            total = total.saturating_add(metadata.len());
        }
    }
    total
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OnlineCacheClearReport {
    pub removed_files: u64,
    pub failed_files: u64,
    pub freed_bytes: u64,
}

/// Remove X-MUSIC-owned online cache files from `cache_dir` (including stale
/// `.part-*` downloads). Unrelated files are never touched.
pub fn clear_online_cache(cache_dir: &Path) -> io::Result<OnlineCacheClearReport> {
    let entries = match fs::read_dir(cache_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(OnlineCacheClearReport::default());
        }
        Err(error) => return Err(error),
    };
    let mut report = OnlineCacheClearReport::default();
    for entry in entries.flatten() {
        if !is_online_cache_file(&entry.file_name()) {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            report.failed_files = report.failed_files.saturating_add(1);
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        match fs::remove_file(entry.path()) {
            Ok(()) => {
                report.removed_files = report.removed_files.saturating_add(1);
                report.freed_bytes = report.freed_bytes.saturating_add(metadata.len());
            }
            Err(_) => {
                report.failed_files = report.failed_files.saturating_add(1);
            }
        }
    }
    Ok(report)
}

pub fn load() -> LoadResult {
    load_from(&default_state_path())
}

pub fn load_from(path: &Path) -> LoadResult {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return LoadResult {
                state: AppState::default(),
                path: path.to_path_buf(),
                saved_json: None,
                status: LoadStatus::FirstRun,
            };
        }
        Err(_) => {
            return LoadResult {
                state: AppState::default(),
                path: path.to_path_buf(),
                saved_json: None,
                status: LoadStatus::ReadFailed,
            };
        }
    };
    let json = match String::from_utf8(bytes) {
        Ok(json) => json,
        Err(_) => {
            quarantine_invalid_file(path);
            return restored_defaults(path);
        }
    };

    match restore_state(&json) {
        Ok(state) => {
            LoadResult {
                state,
                path: path.to_path_buf(),
                // Keep the raw file as the baseline so sanitization/migrations
                // (for example removing legacy demo rows) are persisted once
                // the throttled autosave runs.
                saved_json: Some(json),
                status: LoadStatus::Loaded,
            }
        }
        Err(PersistenceError::UnsupportedSchemaVersion { .. }) => LoadResult {
            state: AppState::default(),
            path: path.to_path_buf(),
            saved_json: None,
            status: LoadStatus::UnsupportedVersion,
        },
        Err(_) => {
            quarantine_invalid_file(path);
            restored_defaults(path)
        }
    }
}

fn restored_defaults(path: &Path) -> LoadResult {
    LoadResult {
        state: AppState::default(),
        path: path.to_path_buf(),
        saved_json: None,
        status: LoadStatus::RestoredDefaults,
    }
}

pub fn save_to(path: &Path, state: &AppState) -> Result<String, StorageError> {
    let snapshot = PersistedState::from_state(state)
        .to_json()
        .map_err(StorageError::InvalidState)?;
    write_snapshot(path, &snapshot).map_err(StorageError::Io)?;
    Ok(snapshot)
}

fn quarantine_invalid_file(path: &Path) {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let process_id = std::process::id();
    for attempt in 0..UNIQUE_FILE_ATTEMPTS {
        let backup = backup_path(path, &format!(".invalid-{stamp}-{process_id}-{attempt}"));
        match copy_file_to_new_backup(path, &backup) {
            Ok(()) => {
                let _ = retry_transient_file_lock(|| fs::remove_file(path));
                return;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(_) => return,
        }
    }
}

fn backup_path(path: &Path, suffix: &str) -> PathBuf {
    let file_name = path
        .file_name()
        .unwrap_or_else(|| OsStr::new(STATE_FILE_NAME));
    let mut backup_name = OsString::new();
    backup_name.push(file_name);
    backup_name.push(suffix);
    path.with_file_name(backup_name)
}

fn copy_file_to_new_backup(source: &Path, backup: &Path) -> io::Result<()> {
    let mut source_file = fs::File::open(source)?;
    let mut backup_file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(backup)?;
    let copy_result = (|| {
        io::copy(&mut source_file, &mut backup_file)?;
        backup_file.sync_all()
    })();
    drop(source_file);
    drop(backup_file);
    if let Err(error) = copy_result {
        remove_file_best_effort(backup);
        return Err(error);
    }
    Ok(())
}

fn write_snapshot(path: &Path, snapshot: &str) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;

    let file_name = path
        .file_name()
        .unwrap_or_else(|| OsStr::new(STATE_FILE_NAME));
    let (mut file, temp_path) = create_temp_snapshot_file(parent, file_name)?;
    let write_result = (|| {
        file.write_all(snapshot.as_bytes())?;
        file.sync_all()
    })();
    drop(file);
    if let Err(error) = write_result {
        remove_file_best_effort(&temp_path);
        return Err(error);
    }
    let replace_result = replace_snapshot(&temp_path, path);
    if replace_result.is_err() {
        remove_file_best_effort(&temp_path);
    }
    replace_result
}

fn create_temp_snapshot_file(parent: &Path, file_name: &OsStr) -> io::Result<(fs::File, PathBuf)> {
    let process_id = std::process::id();
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    for _ in 0..UNIQUE_FILE_ATTEMPTS {
        let sequence = NEXT_TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let mut temp_name = OsString::from(".");
        temp_name.push(file_name);
        temp_name.push(format!(".tmp-{process_id}-{nonce:x}-{sequence:x}"));
        let temp_path = parent.join(temp_name);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
        {
            Ok(file) => return Ok((file, temp_path)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate a unique state snapshot temporary file",
    ))
}

#[cfg(not(windows))]
fn replace_snapshot(temp_path: &Path, target_path: &Path) -> io::Result<()> {
    fs::rename(temp_path, target_path)
}

#[cfg(windows)]
fn replace_snapshot(temp_path: &Path, target_path: &Path) -> io::Result<()> {
    retry_transient_file_lock(|| fs::rename(temp_path, target_path))
}

#[cfg(windows)]
fn is_transient_file_lock(error: &io::Error) -> bool {
    const ERROR_ACCESS_DENIED: i32 = 5;
    const ERROR_SHARING_VIOLATION: i32 = 32;
    const ERROR_LOCK_VIOLATION: i32 = 33;
    matches!(
        error.raw_os_error(),
        Some(ERROR_ACCESS_DENIED) | Some(ERROR_SHARING_VIOLATION) | Some(ERROR_LOCK_VIOLATION)
    )
}

#[cfg(windows)]
fn retry_transient_file_lock<T>(mut operation: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    const MAX_ATTEMPTS: u8 = 8;
    const RETRY_DELAY_MS: u64 = 10;

    for attempt in 0..MAX_ATTEMPTS {
        match operation() {
            Ok(value) => return Ok(value),
            Err(error)
                if attempt + 1 < MAX_ATTEMPTS
                    && is_transient_file_lock(&error) =>
            {
                std::thread::sleep(std::time::Duration::from_millis(RETRY_DELAY_MS));
            }
            Err(error) => return Err(error),
        }
    }
    unreachable!("retry_transient_file_lock loop always returns")
}

#[cfg(not(windows))]
fn retry_transient_file_lock<T>(mut operation: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    operation()
}

fn remove_file_best_effort(path: &Path) {
    let _ = retry_transient_file_lock(|| fs::remove_file(path));
}

pub struct PersistenceManager {
    path: PathBuf,
    last_saved_json: Option<String>,
    dirty_ms: u32,
    last_failed_json: Option<String>,
    read_only: bool,
}

impl PersistenceManager {
    pub fn new(path: PathBuf, saved_json: Option<String>) -> Self {
        Self {
            path,
            last_saved_json: saved_json,
            dirty_ms: 0,
            last_failed_json: None,
            read_only: false,
        }
    }

    /// Build a manager whose baseline matches the loaded state.
    ///
    /// First-run and fallback states have no saved snapshot on disk. Using
    /// their canonical JSON as the baseline prevents a mere launch from
    /// creating or overwriting the state file before the user changes anything.
    pub fn from_load(load: &LoadResult) -> Self {
        let baseline = load
            .saved_json
            .clone()
            .or_else(|| PersistedState::from_state(&load.state).to_json().ok());
        let mut manager = Self::new(load.path.clone(), baseline);
        manager.read_only = matches!(
            load.status,
            LoadStatus::ReadFailed | LoadStatus::UnsupportedVersion
        );
        manager
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn save_snapshot(&mut self, snapshot: &str) -> io::Result<()> {
        write_snapshot(&self.path, snapshot)
    }

    /// Accumulate elapsed time and report whether a snapshot should be built
    /// and compared now. This avoids cloning and serializing the whole state on
    /// every UI tick.
    pub fn tick_lazy(&mut self, delta_ms: u32) -> bool {
        if self.read_only {
            return false;
        }
        self.dirty_ms = self.dirty_ms.saturating_add(delta_ms);
        let threshold = if self.last_failed_json.is_some() {
            AUTOSAVE_RETRY_MS
        } else {
            AUTOSAVE_INTERVAL_MS
        };
        self.dirty_ms >= threshold
    }

    pub fn tick_snapshot(&mut self, state: &AppState) -> AutoSaveOutcome {
        if self.read_only {
            return AutoSaveOutcome::Idle;
        }
        let Ok(snapshot) = PersistedState::from_state(state).to_json() else {
            self.dirty_ms = 0;
            return AutoSaveOutcome::Failed;
        };
        if self.last_saved_json.as_deref() == Some(snapshot.as_str()) {
            self.dirty_ms = 0;
            self.last_failed_json = None;
            return AutoSaveOutcome::Idle;
        }

        let retrying_same_failure = self.last_failed_json.as_deref() == Some(snapshot.as_str());
        self.dirty_ms = 0;

        match self.save_snapshot(&snapshot) {
            Ok(()) => {
                self.last_saved_json = Some(snapshot);
                self.last_failed_json = None;
                AutoSaveOutcome::Saved
            }
            Err(_) => {
                let first_failure = !retrying_same_failure;
                self.last_failed_json = Some(snapshot);
                if first_failure {
                    AutoSaveOutcome::Failed
                } else {
                    AutoSaveOutcome::Idle
                }
            }
        }
    }

    pub fn tick(&mut self, state: &AppState, delta_ms: u32) -> AutoSaveOutcome {
        if !self.tick_lazy(delta_ms) {
            return AutoSaveOutcome::Idle;
        }
        self.tick_snapshot(state)
    }

    pub fn flush(&mut self, state: &AppState) -> bool {
        if self.read_only {
            return false;
        }
        let Ok(snapshot) = PersistedState::from_state(state).to_json() else {
            return false;
        };
        if self.last_saved_json.as_deref() == Some(snapshot.as_str()) {
            self.dirty_ms = 0;
            self.last_failed_json = None;
            return true;
        }
        match self.save_snapshot(&snapshot) {
            Ok(()) => {
                self.last_saved_json = Some(snapshot);
                self.last_failed_json = None;
                self.dirty_ms = 0;
                true
            }
            Err(_) => {
                self.last_failed_json = Some(snapshot);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

    fn temp_dir(name: &str) -> PathBuf {
        let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "x-music-storage-{}-{id}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn invalid_backups(dir: &Path) -> Vec<PathBuf> {
        fs::read_dir(dir)
            .expect("read dir")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.to_string_lossy().contains(".invalid-"))
            .collect()
    }

    fn preserved_backups(dir: &Path) -> Vec<PathBuf> {
        fs::read_dir(dir)
            .expect("read dir")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.to_string_lossy().contains(".preserved-"))
            .collect()
    }

    fn assert_no_temp_files(dir: &Path) {
        let temps: Vec<_> = fs::read_dir(dir)
            .expect("read dir")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(temps.is_empty(), "unexpected temporary files: {temps:?}");
    }

    #[test]
    fn temporary_snapshot_names_are_unique() {
        let dir = temp_dir("unique-temp");
        let (first_file, first_path) =
            create_temp_snapshot_file(&dir, OsStr::new("state.json")).expect("first temp");
        let (second_file, second_path) =
            create_temp_snapshot_file(&dir, OsStr::new("state.json")).expect("second temp");

        assert_ne!(first_path, second_path);
        let first_name = first_path.file_name().expect("first name").to_string_lossy();
        assert!(first_name.starts_with(".state.json.tmp-"));
        drop(first_file);
        drop(second_file);
        fs::remove_file(first_path).expect("remove first temp");
        fs::remove_file(second_path).expect("remove second temp");
        assert_no_temp_files(&dir);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_file_starts_empty_without_writing() {
        let dir = temp_dir("missing");
        let path = dir.join("state.json");
        let loaded = load_from(&path);
        assert_eq!(loaded.status, LoadStatus::FirstRun);
        assert_eq!(loaded.state, AppState::default());
        assert!(!path.exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn save_and_load_roundtrip_preserves_settings_and_playlists() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("nested").join("state.json");
        let mut state = AppState::default();
        state.library.settings.theme = x_music_core::ThemeId::EditorialMono;
        state.playback.volume = 0.35;
        state.create_playlist("Night Train", "Late drive", vec![x_music_core::TrackId(2)]);

        save_to(&path, &state).expect("save");
        assert!(path.exists());
        let loaded = load_from(&path);
        assert_eq!(loaded.status, LoadStatus::Loaded);
        assert!(loaded.saved_json.is_some());
        assert!(!loaded.state.playback.is_playing);
        assert_eq!(loaded.state.library.settings.theme, x_music_core::ThemeId::EditorialMono);
        assert!((loaded.state.playback.volume - 0.35).abs() < f32::EPSILON);
        assert!(loaded.state.library.playlists.iter().any(|p| p.name == "Night Train"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn invalid_file_is_quarantined_and_falls_back_to_empty_state() {
        let dir = temp_dir("invalid");
        let path = dir.join("state.json");
        fs::write(&path, "{ definitely not json").expect("write invalid");
        let loaded = load_from(&path);
        assert_eq!(loaded.status, LoadStatus::RestoredDefaults);
        assert_eq!(loaded.state, AppState::default());
        assert!(!path.exists());
        let backups: Vec<_> = fs::read_dir(&dir)
            .expect("read dir")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().contains(".invalid-"))
            .collect();
        assert_eq!(backups.len(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn invalid_utf8_is_quarantined_without_data_loss() {
        let dir = temp_dir("invalid-utf8");
        let path = dir.join("state.json");
        let original = [0xff, 0xfe, b'{', b'}'];
        fs::write(&path, original).expect("write invalid utf8");

        let loaded = load_from(&path);
        assert_eq!(loaded.status, LoadStatus::RestoredDefaults);
        assert_eq!(loaded.state, AppState::default());
        assert!(!path.exists());

        let backups = invalid_backups(&dir);
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read(&backups[0]).expect("read backup"), original);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn quarantine_preserves_existing_backups() {
        let dir = temp_dir("invalid-collision");
        let path = dir.join("state.json");
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_secs();
        let process_id = std::process::id();
        let mut sentinels = Vec::new();
        for offset in -3_i64..=3 {
            let second = (stamp as i64 + offset) as u64;
            for attempt in 0..=1 {
                let backup = dir.join(format!(
                    "state.json.invalid-{second}-{process_id}-{attempt}"
                ));
                let content = format!("existing-{offset}-{attempt}");
                fs::write(&backup, &content).expect("write sentinel");
                sentinels.push((backup, content));
            }
        }

        fs::write(&path, b"first corrupt snapshot").expect("write first corrupt");
        let first = load_from(&path);
        assert_eq!(first.status, LoadStatus::RestoredDefaults);
        assert!(!path.exists());

        fs::write(&path, b"second corrupt snapshot").expect("write second corrupt");
        let second = load_from(&path);
        assert_eq!(second.status, LoadStatus::RestoredDefaults);
        assert!(!path.exists());

        for (backup, content) in &sentinels {
            assert_eq!(fs::read_to_string(backup).expect("read sentinel"), *content);
        }
        let backups = invalid_backups(&dir);
        assert!(backups.len() >= sentinels.len() + 2);
        let contents: Vec<_> = backups
            .iter()
            .map(|backup| fs::read_to_string(backup).expect("read backup"))
            .collect();
        assert!(contents.iter().any(|content| content == "first corrupt snapshot"));
        assert!(contents.iter().any(|content| content == "second corrupt snapshot"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn read_failed_load_is_read_only_and_preserves_existing_target() {
        let dir = temp_dir("preserve-read-failed");
        let path = dir.join("state.json");
        let original = b"unreadable-but-user-owned-state".to_vec();
        fs::write(&path, &original).expect("write original state");

        let loaded = LoadResult {
            state: AppState::default(),
            path: path.clone(),
            saved_json: None,
            status: LoadStatus::ReadFailed,
        };
        let mut manager = PersistenceManager::from_load(&loaded);
        let mut state = loaded.state;

        assert_eq!(manager.tick(&state, AUTOSAVE_INTERVAL_MS), AutoSaveOutcome::Idle);
        assert_eq!(fs::read(&path).expect("read original"), original);
        assert!(preserved_backups(&dir).is_empty());

        state.playback.volume = 0.62;
        assert_eq!(manager.tick(&state, AUTOSAVE_INTERVAL_MS), AutoSaveOutcome::Idle);
        assert!(!manager.flush(&state));
        assert_no_temp_files(&dir);
        assert_eq!(fs::read(&path).expect("read original"), original);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn unsupported_schema_version_is_preserved_without_quarantine() {
        let dir = temp_dir("unsupported-schema");
        let path = dir.join("state.json");
        let original = br#"{"schema_version":2,"state":{}}"#.to_vec();
        fs::write(&path, &original).expect("write original state");

        let loaded = load_from(&path);
        assert_eq!(loaded.status, LoadStatus::UnsupportedVersion);
        assert_eq!(fs::read(&path).expect("read original"), original);
        assert!(invalid_backups(&dir).is_empty());
        let mut manager = PersistenceManager::from_load(&loaded);
        let mut state = loaded.state;
        state.playback.volume = 0.73;
        assert_eq!(manager.tick(&state, AUTOSAVE_INTERVAL_MS), AutoSaveOutcome::Idle);
        assert!(!manager.flush(&state));
        assert_no_temp_files(&dir);
        assert_eq!(fs::read(&path).expect("read original"), original);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn replacing_existing_snapshot_leaves_no_temporary_files() {
        let dir = temp_dir("replace-existing");
        let path = dir.join("state.json");
        let mut state = AppState::default();
        state.playback.volume = 0.2;
        let first = save_to(&path, &state).expect("first save");

        state.playback.volume = 0.8;
        let second = save_to(&path, &state).expect("second save");
        assert_ne!(first, second);
        assert_eq!(fs::read_to_string(&path).expect("read state"), second);
        assert_no_temp_files(&dir);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn failed_autosave_preserves_data_and_honors_retry_interval() {
        let dir = temp_dir("autosave-failure");
        let path = dir.join("state.json");
        let occupied = path.join("occupied");
        let sentinel = occupied.join("keep.txt");
        fs::create_dir_all(&occupied).expect("block target");
        fs::write(&sentinel, b"keep").expect("write sentinel");
        let mut manager = PersistenceManager::new(path.clone(), None);
        let state = AppState::default();

        assert_eq!(manager.tick(&state, 999), AutoSaveOutcome::Idle);
        assert_eq!(manager.tick(&state, 1), AutoSaveOutcome::Failed);
        assert_no_temp_files(&dir);
        assert_eq!(fs::read(&sentinel).expect("read sentinel"), b"keep");

        assert_eq!(manager.tick(&state, 4_999), AutoSaveOutcome::Idle);
        assert_eq!(manager.tick(&state, 1), AutoSaveOutcome::Idle);
        assert_no_temp_files(&dir);
        assert_eq!(fs::read(&sentinel).expect("read sentinel"), b"keep");

        fs::remove_dir_all(&path).expect("unblock target");
        assert!(manager.flush(&state));
        let restored = restore_state(&fs::read_to_string(&path).expect("read state"))
            .expect("restore state");
        assert!(!restored.playback.is_playing);
        assert!((restored.playback.volume - state.playback.volume).abs() < f32::EPSILON);
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(windows)]
    #[test]
    fn read_failure_during_lock_stays_read_only_after_unlock() {
        use std::os::windows::fs::OpenOptionsExt;

        let dir = temp_dir("preserve-locked-read");
        let path = dir.join("state.json");
        let original = b"locked user state".to_vec();
        fs::write(&path, &original).expect("write original state");

        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .expect("lock state file");
        let loaded = load_from(&path);
        assert_eq!(loaded.status, LoadStatus::ReadFailed);
        let mut manager = PersistenceManager::from_load(&loaded);
        let mut state = loaded.state;
        state.playback.volume = 0.67;

        assert_eq!(manager.tick(&state, AUTOSAVE_INTERVAL_MS), AutoSaveOutcome::Idle);
        assert_no_temp_files(&dir);
        assert!(preserved_backups(&dir).is_empty());
        drop(lock);

        assert_eq!(manager.tick(&state, AUTOSAVE_RETRY_MS), AutoSaveOutcome::Idle);
        assert!(!manager.flush(&state));
        assert_no_temp_files(&dir);
        assert_eq!(fs::read(&path).expect("read original"), original);
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(windows)]
    #[test]
    fn failed_save_preserves_previous_snapshot_and_cleans_temporary_file() {
        use std::os::windows::fs::OpenOptionsExt;

        let dir = temp_dir("locked-target");
        let path = dir.join("state.json");
        let mut state = AppState::default();
        state.playback.volume = 0.2;
        let previous = save_to(&path, &state).expect("initial save");

        state.playback.volume = 0.8;
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .expect("lock state file");
        let result = save_to(&path, &state);
        assert!(matches!(result, Err(StorageError::Io(_))));
        assert_no_temp_files(&dir);
        drop(lock);

        assert_eq!(fs::read_to_string(&path).expect("read old state"), previous);
        let next = save_to(&path, &state).expect("save after unlock");
        assert_ne!(next, previous);
        assert_eq!(fs::read_to_string(&path).expect("read new state"), next);
        assert_no_temp_files(&dir);
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(windows)]
    #[test]
    fn save_retries_transient_windows_share_violation() {
        use std::os::windows::fs::OpenOptionsExt;
        use std::time::{Duration, Instant};

        let dir = temp_dir("transient-lock");
        let path = dir.join("state.json");
        let mut state = AppState::default();
        state.playback.volume = 0.2;
        let previous = save_to(&path, &state).expect("initial save");

        state.playback.volume = 0.7;
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .expect("lock state file");
        let watched = dir.clone();
        let releaser = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(2);
            while Instant::now() < deadline {
                let temp_seen = fs::read_dir(&watched)
                    .expect("read watched dir")
                    .filter_map(Result::ok)
                    .any(|entry| entry.file_name().to_string_lossy().contains(".tmp-"));
                if temp_seen {
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            std::thread::sleep(Duration::from_millis(3));
            drop(lock);
        });

        let result = save_to(&path, &state);
        releaser.join().expect("release state lock");
        assert_no_temp_files(&dir);
        let saved = result.expect("save should retry a transient rename lock");
        assert_ne!(saved, previous);
        assert_eq!(fs::read_to_string(&path).expect("read state"), saved);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn autosave_throttles_changes_and_flushes_immediately() {
        let dir = temp_dir("autosave");
        let path = dir.join("state.json");
        let mut manager = PersistenceManager::new(path.clone(), None);
        let mut state = AppState::default();

        assert_eq!(manager.tick(&state, 250), AutoSaveOutcome::Idle);
        assert!(!path.exists());
        assert_eq!(manager.tick(&state, 750), AutoSaveOutcome::Saved);
        assert!(path.exists());
        assert_eq!(manager.tick(&state, 1_000), AutoSaveOutcome::Idle);

        state.playback.volume = 0.25;
        assert_eq!(manager.tick(&state, 250), AutoSaveOutcome::Idle);
        assert!(manager.flush(&state));
        let restored = restore_state(&fs::read_to_string(&path).expect("read")).expect("restore");
        assert!((restored.playback.volume - 0.25).abs() < f32::EPSILON);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn launch_does_not_write_until_state_changes() {
        let dir = temp_dir("launch-baseline");
        let path = dir.join("state.json");
        let loaded = load_from(&path);
        assert_eq!(loaded.status, LoadStatus::FirstRun);
        let mut manager = PersistenceManager::from_load(&loaded);
        let mut state = loaded.state;

        assert_eq!(manager.tick(&state, AUTOSAVE_INTERVAL_MS), AutoSaveOutcome::Idle);
        assert!(!path.exists());

        state.playback.volume = 0.6;
        assert_eq!(manager.tick(&state, AUTOSAVE_INTERVAL_MS), AutoSaveOutcome::Saved);
        assert!(path.exists());

        state.playback.volume = 0.4;
        assert_eq!(manager.tick(&state, AUTOSAVE_INTERVAL_MS), AutoSaveOutcome::Saved);
        let restored = restore_state(&fs::read_to_string(&path).expect("read")).expect("restore");
        assert!((restored.playback.volume - 0.4).abs() < f32::EPSILON);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn online_cache_path_is_stable_per_provider_and_remote_track() {
        let cache_dir = default_online_cache_dir();
        let first = online_cache_path(&cache_dir, "gd-studio", "track-123");
        let second = online_cache_path(&cache_dir, "gd-studio", "track-123");
        assert_eq!(first, second);
        assert_eq!(
            first.extension().and_then(|ext| ext.to_str()),
            Some("mp3")
        );
        assert_ne!(first, online_cache_path(&cache_dir, "gd-studio", "track-124"));
        assert_ne!(
            first,
            online_cache_path(&cache_dir, "other-provider", "track-123")
        );
        assert_eq!(first.parent(), Some(cache_dir.as_path()));
        let flac =
            online_cache_path_with_extension(&cache_dir, "gd-studio", "track-123", "flac");
        assert_eq!(flac.extension().and_then(|ext| ext.to_str()), Some("flac"));
        assert_eq!(first.with_extension("flac"), flac);
    }

    #[test]
    fn legacy_online_cache_path_matches_old_track_id_scheme() {
        let cache_dir = default_online_cache_dir();
        let legacy = legacy_online_cache_path(&cache_dir, "gd-studio", "track-123");
        let name = legacy.file_name().unwrap().to_string_lossy();
        let expected_hash = {
            let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
            for byte in "online:gd-studio:track-123".bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x1000_0000_01b3);
            }
            (hash as u32).max(1)
        };
        assert_eq!(name, format!("online-{expected_hash:08x}.mp3"));
        assert_ne!(
            legacy,
            online_cache_path(&cache_dir, "gd-studio", "track-123")
        );
    }

    #[test]
    fn cached_lyrics_roundtrip_and_translation_cleanup() {
        let dir = temp_dir("lyrics-cache");
        let cache = dir.join("lyrics");
        let audio = dir.join("song.flac");
        save_cached_lyrics_in(
            &cache,
            &audio,
            0,
            "[00:01.00]Hello",
            Some("[00:01.00]你好"),
        )
        .expect("save cached lyrics");
        assert_eq!(
            load_cached_lyrics_in(&cache, &audio, 0),
            Some((
                "[00:01.00]Hello".to_owned(),
                Some("[00:01.00]你好".to_owned())
            ))
        );
        assert_ne!(
            cached_lyrics_path_in(&cache, &audio, 0, false),
            cached_lyrics_path_in(&cache, &audio, 60_000, false)
        );

        save_cached_lyrics_in(&cache, &audio, 0, "[00:01.00]Hello", None)
            .expect("replace cached lyrics");
        assert_eq!(
            load_cached_lyrics_in(&cache, &audio, 0),
            Some(("[00:01.00]Hello".to_owned(), None))
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn online_cache_size_and_clear_only_touch_cache_files() {
        let dir = temp_dir("cache-clear");
        fs::write(dir.join("online-0123456789abcdef.mp3"), vec![1_u8; 100]).unwrap();
        fs::write(dir.join("online-12345678.part-42"), vec![2_u8; 50]).unwrap();
        fs::write(dir.join("keep.txt"), vec![3_u8; 70]).unwrap();
        fs::write(dir.join("online-song.mp3"), vec![4_u8; 40]).unwrap();
        assert_eq!(online_cache_size(&dir), 150);

        let report = clear_online_cache(&dir).expect("cache clear");
        assert_eq!(
            report,
            OnlineCacheClearReport {
                removed_files: 2,
                failed_files: 0,
                freed_bytes: 150,
            }
        );
        assert_eq!(online_cache_size(&dir), 0);
        assert!(dir.join("keep.txt").is_file());
        assert!(dir.join("online-song.mp3").is_file());
        assert!(!dir.join("online-0123456789abcdef.mp3").exists());
        assert!(!dir.join("online-12345678.part-42").exists());

        assert_eq!(online_cache_dir(Some("  ")), default_online_cache_dir());
        let custom = dir.join("nested");
        assert_eq!(
            online_cache_dir(Some(custom.to_string_lossy().as_ref())),
            custom
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
