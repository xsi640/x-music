use std::fs::File;
use std::path::Path;
use std::sync::OnceLock;

use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::common::Tier;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{Duration, Time, TimeBase};

use crate::error::{EngineError, Result};

pub(crate) struct SymphoniaTrackInfo {
    pub track_id: u32,
    pub codec_params: AudioCodecParameters,
    pub duration_ms: Option<u64>,
    pub time_base: Option<TimeBase>,
    pub delay: Option<u32>,
}

pub(crate) fn open_symphonia_format(path: &Path) -> Result<Box<dyn FormatReader>> {
    let file = File::open(path).map_err(|err| {
        EngineError::Decode(format!("failed to open '{}': {err}", path.display()))
    })?;
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|value| value.to_str()) {
        hint.with_extension(extension);
    }
    symphonia::default::get_probe()
        .probe(&hint, stream, FormatOptions::default(), MetadataOptions::default())
        .map_err(|err| EngineError::Decode(format!("failed to probe audio: {err}")))
}

pub(crate) fn symphonia_codecs() -> &'static CodecRegistry {
    static REGISTRY: OnceLock<CodecRegistry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut registry = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut registry);
        registry.register_audio_decoder_at_tier::<symphonia_opus::OpusDecoder>(Tier::Fallback);
        registry
    })
}

pub(crate) fn inspect_symphonia_track(format: &dyn FormatReader) -> Result<SymphoniaTrackInfo> {
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| EngineError::Metadata("no audio track found".into()))?;
    let codec_params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .cloned()
        .ok_or_else(|| EngineError::Metadata("audio track has no codec parameters".into()))?;
    let duration_ms = track_duration_ms(format, track).or_else(|| {
        let rate = codec_params.sample_rate?;
        let frames = track.num_frames?;
        Some(frames.saturating_mul(1000) / u64::from(rate.max(1)))
    });
    Ok(SymphoniaTrackInfo {
        track_id: track.id,
        codec_params,
        duration_ms,
        time_base: track.time_base,
        delay: track.delay,
    })
}

fn track_duration_ms(format: &dyn FormatReader, track: &symphonia::core::formats::Track) -> Option<u64> {
    if let Some(duration) = track
        .time_base
        .and_then(|time_base| track.duration.and_then(|duration| time_base.calc_duration(duration)))
    {
        return Some(time_to_ms(duration));
    }
    let media = format.media_info();
    media
        .time_base
        .and_then(|time_base| media.duration.and_then(|duration| time_base.calc_duration(duration)))
        .map(time_to_ms)
}

pub(crate) fn time_to_ms(time: Time) -> u64 {
    time.as_millis().max(0).min(i128::from(u64::MAX)) as u64
}

pub(crate) fn frames_for_duration(
    time_base: Option<TimeBase>,
    duration: Duration,
    sample_rate: u32,
) -> usize {
    let Some(frames) = time_base
        .and_then(|time_base| time_base.calc_duration(duration))
        .map(|time| (time.as_secs_f64() * f64::from(sample_rate.max(1))).round())
    else {
        return 0;
    };
    if !frames.is_finite() || frames <= 0.0 {
        0
    } else {
        frames.min(f64::from(u32::MAX)) as usize
    }
}

pub(crate) fn decoder_options() -> AudioDecoderOptions {
    AudioDecoderOptions::default().gapless(false)
}
