//! Headless local music library and audio playback engine for X-MUSIC.
//!
//! This crate intentionally has no dependency on GPUI. It owns:
//! - recursive local file scanning and metadata extraction (`library`)
//! - LRC/sidecar/embedded lyric loading (`lyrics`)
//! - file decoding, queue state and audio output (`playback`)
//!
//! The UI layer only consumes the public API exposed here.

#![forbid(unsafe_code)]

pub mod error;
pub mod library;
pub mod lyrics;
mod media_probe;
pub mod playback;
pub mod provider;
pub mod provider_community;
mod stream;

pub use error::{EngineError, Result};
pub use library::{
    CoverArt, Library, LibraryTrack, LyricsSource, MediaFormat, ScanIssue, ScanOptions,
    ScanProgress, ScanReport, TrackLyrics, audio_file_has_cue_tracks,
};
pub use playback::{
    PlaybackEngine, PlayerCommand, PlayerEvent, PlayerSnapshot, PlaybackState, RepeatMode,
};
pub use playback::can_probe_audio;
pub use provider::{
    CancellationToken, MusicProvider, ProviderCapabilities, ProviderError, ProviderErrorCode,
    ProviderId, ProviderRegistry, ProviderResult, ProviderSearchOutcome, ProviderSearchPage,
    ProviderLyrics, ProviderSearchRequest, ProviderStream, ProviderTrack, ProviderTrackInfo,
    download_url_to_file, download_url_to_file_streaming,
};
pub use provider_community::CommunityProvider;
pub use stream::{StreamWait, streaming_marker_path};
