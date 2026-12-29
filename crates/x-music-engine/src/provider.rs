//! Provider capability protocol for optional online music services.
//!
//! X-MUSIC is local-first: providers are optional, explicitly registered
//! sources. The UI decides what to show from [`ProviderCapabilities`] instead
//! of probing failures, and every provider reports failures with stable error
//! codes so one unavailable service never blocks local search or other
//! providers.

use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use crate::stream::{StreamWait, streaming_marker_path};

const MAX_DOWNLOAD_BYTES: u64 = 256 * 1024 * 1024;
const DOWNLOAD_TIMEOUT_SECS: u64 = 180;

/// Download a provider-resolved media URL into `dest` atomically.
///
/// The body is streamed to a `.part` sibling and renamed on success so the
/// playback engine never observes a partially written file. The destination is
/// replaced only after a complete transfer.
pub fn download_url_to_file(url: &str, dest: &Path) -> ProviderResult<PathBuf> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            ProviderError::new(
                ProviderErrorCode::Unknown,
                format!("create cache directory: {error}"),
            )
        })?;
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(DOWNLOAD_TIMEOUT_SECS)))
        .proxy(ureq::Proxy::try_from_env())
        .build()
        .into();
    let mut response = agent
        .get(url)
        .header("User-Agent", "X-MUSIC/0.1")
        .call()
        .map_err(map_download_error)?;
    let mut reader = response.body_mut().as_reader();
    let temp_path = dest.with_extension(format!("part-{}", std::process::id()));
    let mut file = std::fs::File::create(&temp_path).map_err(|error| {
        ProviderError::new(
            ProviderErrorCode::Unknown,
            format!("create download file: {error}"),
        )
    })?;
    let mut buffer = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let read = reader.read(&mut buffer).map_err(|error| {
            let _ = std::fs::remove_file(&temp_path);
            ProviderError::new(ProviderErrorCode::NetworkUnavailable, error.to_string())
        })?;
        if read == 0 {
            break;
        }
        total = total.saturating_add(read as u64);
        if total > MAX_DOWNLOAD_BYTES {
            drop(file);
            let _ = std::fs::remove_file(&temp_path);
            return Err(ProviderError::new(
                ProviderErrorCode::InvalidResponse,
                "download exceeds size limit",
            ));
        }
        file.write_all(&buffer[..read]).map_err(|error| {
            let _ = std::fs::remove_file(&temp_path);
            ProviderError::new(
                ProviderErrorCode::Unknown,
                format!("write download file: {error}"),
            )
        })?;
    }
    file.flush().map_err(|error| {
        ProviderError::new(
            ProviderErrorCode::Unknown,
            format!("flush download file: {error}"),
        )
    })?;
    drop(file);
    let mut last_error: Option<std::io::Error> = None;
    const MAX_REPLACE_ATTEMPTS: u8 = 12;
    for attempt in 0..MAX_REPLACE_ATTEMPTS {
        match std::fs::rename(&temp_path, dest) {
            Ok(()) => return Ok(dest.to_path_buf()),
            Err(error) => last_error = Some(error),
        }
        if dest.exists() {
            // On Windows rename cannot replace an existing file. Remove the
            // previous cache entry, but never spin without backoff: a lock on
            // the old cache must leave both the old file and the complete
            // temporary download intact until it clears.
            match std::fs::remove_file(dest) {
                Ok(()) => continue,
                Err(error) => last_error = Some(error),
            }
        }
        if attempt + 1 < MAX_REPLACE_ATTEMPTS {
            std::thread::sleep(Duration::from_millis(80 * u64::from(attempt + 1)));
        }
    }
    let message = last_error
        .map(|error| error.to_string())
        .unwrap_or_else(|| "rename failed".to_owned());
    let _ = std::fs::remove_file(&temp_path);
    Err(ProviderError::new(
        ProviderErrorCode::Unknown,
        format!("move download into place: {message}"),
    ))
}

/// Download a provider-resolved media URL directly into its final cache path
/// while publishing progress, allowing playback to begin before completion.
///
/// A sidecar `.downloading` marker exists until the transfer finishes or is
/// removed on failure, so partial files are never mistaken for completed cache
/// entries.
pub fn download_url_to_file_streaming(
    url: &str,
    dest: &Path,
    stream: &StreamWait,
    mut on_progress: impl FnMut(u64, Option<u64>),
) -> ProviderResult<PathBuf> {
    let marker = streaming_marker_path(dest);
    let result = (|| -> ProviderResult<PathBuf> {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                ProviderError::new(
                    ProviderErrorCode::Unknown,
                    format!("create cache directory: {error}"),
                )
            })?;
        }
        std::fs::write(&marker, b"").map_err(|error| {
            ProviderError::new(
                ProviderErrorCode::Unknown,
                format!("create download marker: {error}"),
            )
        })?;
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(DOWNLOAD_TIMEOUT_SECS)))
            .proxy(ureq::Proxy::try_from_env())
            .build()
            .into();
        let mut response = agent
            .get(url)
            .header("User-Agent", "X-MUSIC/0.1")
            .call()
            .map_err(map_download_error)?;
        let total = response.body().content_length();
        let mut reader = response.body_mut().as_reader();
        let mut file = std::fs::File::create(dest).map_err(|error| {
            ProviderError::new(
                ProviderErrorCode::Unknown,
                format!("create download file: {error}"),
            )
        })?;
        let mut buffer = [0u8; 64 * 1024];
        let mut written: u64 = 0;
        loop {
            let read = reader.read(&mut buffer).map_err(|error| {
                ProviderError::new(ProviderErrorCode::NetworkUnavailable, error.to_string())
            })?;
            if read == 0 {
                break;
            }
            written = written.saturating_add(read as u64);
            if written > MAX_DOWNLOAD_BYTES {
                return Err(ProviderError::new(
                    ProviderErrorCode::InvalidResponse,
                    "download exceeds size limit",
                ));
            }
            file.write_all(&buffer[..read]).map_err(|error| {
                ProviderError::new(
                    ProviderErrorCode::Unknown,
                    format!("write download file: {error}"),
                )
            })?;
            file.flush().map_err(|error| {
                ProviderError::new(
                    ProviderErrorCode::Unknown,
                    format!("flush download file: {error}"),
                )
            })?;
            on_progress(written, total);
        }
        file.flush().map_err(|error| {
            ProviderError::new(
                ProviderErrorCode::Unknown,
                format!("flush download file: {error}"),
            )
        })?;
        drop(file);
        Ok(dest.to_path_buf())
    })();
    match result {
        Ok(path) => {
            stream.complete();
            let _ = std::fs::remove_file(&marker);
            Ok(path)
        }
        Err(error) => {
            stream.fail();
            let _ = std::fs::remove_file(dest);
            let _ = std::fs::remove_file(&marker);
            Err(error)
        }
    }
}

fn map_download_error(error: ureq::Error) -> ProviderError {
    match error {
        ureq::Error::StatusCode(429) => ProviderError::rate_limited(30_000),
        ureq::Error::StatusCode(404) => ProviderError::not_found("http:404"),
        ureq::Error::StatusCode(code) if code >= 500 => {
            ProviderError::new(ProviderErrorCode::Unavailable, format!("http:{code}"))
        }
        ureq::Error::StatusCode(code) => {
            ProviderError::new(ProviderErrorCode::InvalidResponse, format!("http:{code}"))
        }
        ureq::Error::Timeout(_) => ProviderError::new(ProviderErrorCode::Timeout, "timeout"),
        ureq::Error::Io(_) | ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => {
            ProviderError::network("network")
        }
        other => ProviderError::new(ProviderErrorCode::Unknown, other.to_string()),
    }
}

/// Stable provider identifier (not a localized display name).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProviderId(pub String);

impl ProviderId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ProviderId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for ProviderId {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for ProviderId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

/// Explicit capability declaration for a provider.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderCapabilities {
    pub search_tracks: bool,
    pub search_albums: bool,
    pub search_artists: bool,
    pub search_playlists: bool,
    pub stream: bool,
    pub download: bool,
    pub lyrics: bool,
    pub recommendations: bool,
    pub library_sync: bool,
    pub collaboration: bool,
    pub drm: bool,
    pub offline_license: bool,
    pub qualities: Vec<String>,
    pub regions: Vec<String>,
}

impl ProviderCapabilities {
    pub fn supports_search(&self) -> bool {
        self.search_tracks || self.search_albums || self.search_artists || self.search_playlists
    }
}

/// Cooperative cancellation token for provider requests.
#[derive(Clone, Debug, Default)]
pub struct CancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl CancellationToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

/// Stable provider error codes. Display text stays in the UI/i18n layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderErrorCode {
    NetworkUnavailable,
    RateLimited,
    AuthRequired,
    NotFound,
    Unavailable,
    NotSupported,
    Cancelled,
    Timeout,
    InvalidResponse,
    Unknown,
}

impl ProviderErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NetworkUnavailable => "network_unavailable",
            Self::RateLimited => "rate_limited",
            Self::AuthRequired => "auth_required",
            Self::NotFound => "not_found",
            Self::Unavailable => "unavailable",
            Self::NotSupported => "not_supported",
            Self::Cancelled => "cancelled",
            Self::Timeout => "timeout",
            Self::InvalidResponse => "invalid_response",
            Self::Unknown => "unknown",
        }
    }

    pub fn retryable(self) -> bool {
        matches!(
            self,
            Self::NetworkUnavailable | Self::RateLimited | Self::Timeout | Self::Unavailable
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderError {
    pub code: ProviderErrorCode,
    /// Localizable detail key or diagnostic text; never used as UI copy.
    pub detail: String,
    pub retry_after_ms: Option<u64>,
}

impl ProviderError {
    pub fn new(code: ProviderErrorCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
            retry_after_ms: None,
        }
    }

    pub fn with_retry_after(mut self, milliseconds: u64) -> Self {
        self.retry_after_ms = Some(milliseconds);
        self
    }

    pub fn network(detail: impl Into<String>) -> Self {
        Self::new(ProviderErrorCode::NetworkUnavailable, detail)
    }

    pub fn rate_limited(retry_after_ms: u64) -> Self {
        Self::new(ProviderErrorCode::RateLimited, "rate_limited").with_retry_after(retry_after_ms)
    }

    pub fn cancelled() -> Self {
        Self::new(ProviderErrorCode::Cancelled, "cancelled")
    }

    pub fn not_supported(operation: &str) -> Self {
        Self::new(ProviderErrorCode::NotSupported, operation)
    }

    pub fn not_found(detail: impl Into<String>) -> Self {
        Self::new(ProviderErrorCode::NotFound, detail)
    }

    pub fn retryable(&self) -> bool {
        self.code.retryable()
    }
}

pub type ProviderResult<T> = std::result::Result<T, ProviderError>;

/// A track reference returned by an online provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub cover_url: Option<String>,
    pub available_qualities: Vec<String>,
    pub explicit: bool,
}

/// Metadata that accompanies a provider track while resolving a stream,
/// lyrics, or cover art. Providers may use this for name-based fallback
/// sources when the platform track id alone is not enough.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderTrackInfo {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub cover_url: Option<String>,
}

impl From<&ProviderTrack> for ProviderTrackInfo {
    fn from(track: &ProviderTrack) -> Self {
        Self {
            title: track.title.clone(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            duration_ms: track.duration_ms,
            cover_url: track.cover_url.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProviderSearchRequest {
    pub query: String,
    pub limit: usize,
    pub offset: usize,
    pub cancel: CancellationToken,
}

impl ProviderSearchRequest {
    pub fn new(query: impl Into<String>, limit: usize) -> Self {
        Self {
            query: query.into(),
            limit,
            offset: 0,
            cancel: CancellationToken::new(),
        }
    }

    pub fn with_offset(mut self, offset: usize) -> Self {
        self.offset = offset;
        self
    }

    pub fn with_cancel(mut self, cancel: CancellationToken) -> Self {
        self.cancel = cancel;
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderSearchPage {
    pub tracks: Vec<ProviderTrack>,
    pub next_offset: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderStream {
    pub url: String,
    pub quality: Option<String>,
    pub expires_at_ms: Option<u64>,
    pub drm: bool,
}

/// Raw lyric text returned by a provider.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderLyrics {
    pub lyric: String,
    pub translation: Option<String>,
}

/// Optional online music source.
pub trait MusicProvider: Send + Sync {
    fn id(&self) -> &str;

    /// Human readable provider name; UI may show it verbatim.
    fn display_name(&self) -> &str;

    fn capabilities(&self) -> ProviderCapabilities;

    fn search(&self, request: &ProviderSearchRequest) -> ProviderResult<ProviderSearchPage>;

    fn resolve_stream(
        &self,
        _track_id: &str,
        _quality: Option<&str>,
    ) -> ProviderResult<ProviderStream> {
        Err(ProviderError::not_supported("stream"))
    }

    fn resolve_stream_with_info(
        &self,
        track_id: &str,
        _info: &ProviderTrackInfo,
        quality: Option<&str>,
    ) -> ProviderResult<ProviderStream> {
        self.resolve_stream(track_id, quality)
    }

    fn fetch_lyrics(&self, _track_id: &str) -> ProviderResult<ProviderLyrics> {
        Err(ProviderError::not_supported("lyrics"))
    }

    fn fetch_lyrics_with_info(
        &self,
        track_id: &str,
        _info: &ProviderTrackInfo,
    ) -> ProviderResult<ProviderLyrics> {
        self.fetch_lyrics(track_id)
    }

    fn fetch_cover(&self, _track_id: &str, _size: u32) -> ProviderResult<Vec<u8>> {
        Err(ProviderError::not_supported("cover"))
    }

    fn fetch_cover_with_info(
        &self,
        track_id: &str,
        _info: &ProviderTrackInfo,
        size: u32,
    ) -> ProviderResult<Vec<u8>> {
        self.fetch_cover(track_id, size)
    }
}

/// Outcome of one provider in a multi-provider search. A failure is isolated
/// to that provider and never discards results from other sources.
#[derive(Clone, Debug)]
pub struct ProviderSearchOutcome {
    pub provider_id: ProviderId,
    pub provider_name: String,
    pub result: ProviderResult<ProviderSearchPage>,
}

#[derive(Clone, Default)]
pub struct ProviderRegistry {
    providers: Vec<Arc<dyn MusicProvider>>,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a provider. Returns false when the stable provider ID is
    /// already registered; duplicate IDs are ignored to keep persistence keys
    /// unambiguous.
    pub fn register(&mut self, provider: Arc<dyn MusicProvider>) -> bool {
        let id = provider.id();
        if id.trim().is_empty() || self.providers.iter().any(|existing| existing.id() == id) {
            return false;
        }
        self.providers.push(provider);
        true
    }

    pub fn providers(&self) -> &[Arc<dyn MusicProvider>] {
        &self.providers
    }

    pub fn len(&self) -> usize {
        self.providers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.providers.is_empty()
    }

    pub fn capabilities_for(&self, provider_id: &str) -> Option<ProviderCapabilities> {
        self.providers
            .iter()
            .find(|provider| provider.id() == provider_id)
            .map(|provider| provider.capabilities())
    }

    /// Search all registered providers that declare track search. Providers
    /// without track search are skipped instead of being reported as errors.
    pub fn search_all(
        &self,
        query: &str,
        limit: usize,
        cancel: &CancellationToken,
    ) -> Vec<ProviderSearchOutcome> {
        let mut outcomes = Vec::new();
        for provider in &self.providers {
            if !provider.capabilities().search_tracks {
                continue;
            }
            let provider_id = ProviderId::new(provider.id());
            let provider_name = provider.display_name().to_owned();
            let result = if cancel.is_cancelled() {
                Err(ProviderError::cancelled())
            } else {
                let request = ProviderSearchRequest::new(query, limit)
                    .with_offset(0)
                    .with_cancel(cancel.clone());
                provider.search(&request)
            };
            outcomes.push(ProviderSearchOutcome {
                provider_id,
                provider_name,
                result,
            });
        }
        outcomes
    }

    pub fn resolve_stream(
        &self,
        provider_id: &str,
        track_id: &str,
        quality: Option<&str>,
    ) -> ProviderResult<ProviderStream> {
        let provider = self.provider(provider_id)?;
        if !provider.capabilities().stream {
            return Err(ProviderError::not_supported("stream"));
        }
        provider.resolve_stream(track_id, quality)
    }

    fn provider(&self, provider_id: &str) -> ProviderResult<&Arc<dyn MusicProvider>> {
        self.providers
            .iter()
            .find(|provider| provider.id() == provider_id)
            .ok_or_else(|| ProviderError::not_found(format!("provider:{provider_id}")))
    }

    pub fn fetch_lyrics(
        &self,
        provider_id: &str,
        track_id: &str,
    ) -> ProviderResult<ProviderLyrics> {
        let provider = self.provider(provider_id)?;
        if !provider.capabilities().lyrics {
            return Err(ProviderError::not_supported("lyrics"));
        }
        provider.fetch_lyrics(track_id)
    }

    pub fn fetch_cover(
        &self,
        provider_id: &str,
        track_id: &str,
        size: u32,
    ) -> ProviderResult<Vec<u8>> {
        let provider = self.provider(provider_id)?;
        provider.fetch_cover(track_id, size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StubProvider {
        id: &'static str,
        name: &'static str,
        capabilities: ProviderCapabilities,
        fail: bool,
    }

    impl MusicProvider for StubProvider {
        fn id(&self) -> &str {
            self.id
        }

        fn display_name(&self) -> &str {
            self.name
        }

        fn capabilities(&self) -> ProviderCapabilities {
            self.capabilities.clone()
        }

        fn search(&self, request: &ProviderSearchRequest) -> ProviderResult<ProviderSearchPage> {
            if request.cancel.is_cancelled() {
                return Err(ProviderError::cancelled());
            }
            if self.fail {
                return Err(ProviderError::network("offline"));
            }
            Ok(ProviderSearchPage {
                tracks: vec![ProviderTrack {
                    id: "p-1".into(),
                    title: format!("result:{}", request.query),
                    artist: "artist".into(),
                    album: "album".into(),
                    duration_ms: 123_000,
                    cover_url: None,
                    available_qualities: vec!["lossless".into()],
                    explicit: false,
                }],
                next_offset: None,
            })
        }

        fn resolve_stream(
            &self,
            track_id: &str,
            quality: Option<&str>,
        ) -> ProviderResult<ProviderStream> {
            Ok(ProviderStream {
                url: format!("https://example.invalid/{track_id}"),
                quality: quality.map(str::to_owned),
                expires_at_ms: None,
                drm: false,
            })
        }
    }

    fn capabilities(search_tracks: bool, stream: bool) -> ProviderCapabilities {
        ProviderCapabilities {
            search_tracks,
            stream,
            ..ProviderCapabilities::default()
        }
    }

    #[test]
    fn registry_rejects_duplicate_or_empty_provider_ids() {
        let mut registry = ProviderRegistry::new();
        let first: Arc<dyn MusicProvider> = Arc::new(StubProvider {
            id: "plex",
            name: "Plex",
            capabilities: capabilities(true, false),
            fail: false,
        });
        let duplicate: Arc<dyn MusicProvider> = Arc::new(StubProvider {
            id: "plex",
            name: "Other",
            capabilities: capabilities(true, false),
            fail: false,
        });
        let empty: Arc<dyn MusicProvider> = Arc::new(StubProvider {
            id: " ",
            name: "Empty",
            capabilities: capabilities(true, false),
            fail: false,
        });
        assert!(registry.register(first));
        assert!(!registry.register(duplicate));
        assert!(!registry.register(empty));
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn search_all_isolates_provider_failures_and_skips_unsupported() {
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(StubProvider {
            id: "failing",
            name: "Failing",
            capabilities: capabilities(true, false),
            fail: true,
        }));
        registry.register(Arc::new(StubProvider {
            id: "working",
            name: "Working",
            capabilities: capabilities(true, false),
            fail: false,
        }));
        registry.register(Arc::new(StubProvider {
            id: "lyrics-only",
            name: "Lyrics Only",
            capabilities: ProviderCapabilities {
                lyrics: true,
                ..ProviderCapabilities::default()
            },
            fail: false,
        }));
        let outcomes = registry.search_all("jazz", 10, &CancellationToken::new());
        assert_eq!(outcomes.len(), 2);
        assert_eq!(outcomes[0].provider_id.as_str(), "failing");
        assert_eq!(
            outcomes[0].result.as_ref().unwrap_err().code,
            ProviderErrorCode::NetworkUnavailable
        );
        assert_eq!(outcomes[1].provider_id.as_str(), "working");
        assert_eq!(outcomes[1].result.as_ref().unwrap().tracks.len(), 1);
    }

    #[test]
    fn cancelled_search_reports_cancelled_without_calling_provider() {
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(StubProvider {
            id: "working",
            name: "Working",
            capabilities: capabilities(true, false),
            fail: false,
        }));
        let cancel = CancellationToken::new();
        cancel.cancel();
        let outcomes = registry.search_all("jazz", 10, &cancel);
        assert_eq!(
            outcomes[0].result.as_ref().unwrap_err().code,
            ProviderErrorCode::Cancelled
        );
    }

    #[test]
    fn stream_resolution_requires_capability() {
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(StubProvider {
            id: "no-stream",
            name: "No Stream",
            capabilities: capabilities(true, false),
            fail: false,
        }));
        registry.register(Arc::new(StubProvider {
            id: "stream",
            name: "Stream",
            capabilities: capabilities(true, true),
            fail: false,
        }));
        assert_eq!(
            registry
                .resolve_stream("no-stream", "t1", None)
                .unwrap_err()
                .code,
            ProviderErrorCode::NotSupported
        );
        let stream = registry
            .resolve_stream("stream", "t1", Some("lossless"))
            .unwrap();
        assert_eq!(stream.quality.as_deref(), Some("lossless"));
        assert_eq!(
            registry
                .resolve_stream("missing", "t1", None)
                .unwrap_err()
                .code,
            ProviderErrorCode::NotFound
        );
    }
}
