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
pub mod playback;

pub use error::{EngineError, Result};
pub use library::{
    CoverArt, Library, LibraryTrack, LyricsSource, MediaFormat, ScanIssue, ScanOptions,
    ScanReport, TrackLyrics,
};
pub use playback::{
    PlaybackEngine, PlayerCommand, PlayerEvent, PlayerSnapshot, PlaybackState, RepeatMode,
};
