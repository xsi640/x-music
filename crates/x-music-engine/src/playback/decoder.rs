use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use lofty::file::AudioFile;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CodecParameters, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{
    FormatOptions, FormatReader, SeekMode, SeekTo,
};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

use super::output::SharedOutput;
use crate::error::{EngineError, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AudioInfo {
    pub sample_rate: u32,
    pub channels: u16,
    pub duration_ms: u64,
}

/// Read duration and basic stream properties without decoding audio.
pub(crate) fn probe_audio_info(path: &Path) -> Result<AudioInfo> {
    let tagged = lofty::probe::Probe::open(path)
        .map_err(|err| EngineError::Metadata(format!("failed to open '{}': {err}", path.display())))?
        .read()
        .map_err(|err| EngineError::Metadata(format!("failed to read '{}': {err}", path.display())))?;
    let properties = tagged.properties();
    Ok(AudioInfo {
        sample_rate: properties.sample_rate().unwrap_or(0),
        channels: u16::from(properties.channels().unwrap_or(0)),
        duration_ms: properties.duration().as_millis().min(u128::from(u64::MAX)) as u64,
    })
}

pub(crate) fn spawn_decoder(
    path: std::path::PathBuf,
    start_ms: u64,
    target_rate: u32,
    target_channels: u16,
    max_buffered_frames: usize,
    shared: Arc<SharedOutput>,
    stop: Arc<AtomicBool>,
) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("x-music-decoder".into())
        .spawn(move || {
            let result = decode_into_shared(
                &path,
                start_ms,
                target_rate,
                target_channels,
                max_buffered_frames,
                &shared,
                &stop,
            );
            if stop.load(Ordering::Relaxed) {
                return;
            }
            match result {
                Ok(()) => shared.decoder_eof.store(true, Ordering::Release),
                Err(err) => shared.report_error(err.to_string()),
            }
        })
}

fn decode_into_shared(
    path: &Path,
    start_ms: u64,
    target_rate: u32,
    target_channels: u16,
    max_buffered_frames: usize,
    shared: &SharedOutput,
    stop: &AtomicBool,
) -> Result<()> {
    let file = File::open(path)
        .map_err(|err| EngineError::Decode(format!("failed to open '{}': {err}", path.display())))?;
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|ext| ext.to_str()) {
        hint.with_extension(extension);
    }
    let format_options = FormatOptions {
        enable_gapless: true,
        ..Default::default()
    };
    let mut probed = symphonia::default::get_probe()
        .format(&hint, stream, &format_options, &MetadataOptions::default())
        .map_err(|err| EngineError::Decode(format!("failed to probe audio: {err}")))?;
    let format = probe_format_mut(&mut probed.format);

    let (track_id, codec_params, source_rate, _source_channels) = {
        let track = format
            .default_track()
            .ok_or_else(|| EngineError::Decode("no audio track found".into()))?;
        let params = track.codec_params.clone();
        let rate = params.sample_rate.unwrap_or(target_rate).max(1);
        let channels = params.channels.map(|ch| ch.count()).unwrap_or(2).max(1);
        (track.id, params, rate, channels)
    };

    let frames_to_skip = seek_target_frames(format, start_ms, track_id, &codec_params, source_rate)?;

    let mut decoder = symphonia::default::get_codecs()
        .make(&codec_params, &DecoderOptions::default())
        .map_err(|err| EngineError::Decode(format!("failed to create decoder: {err}")))?;

    let target_channels_usize = target_channels as usize;
    let max_samples = max_buffered_frames
        .max(1)
        .saturating_mul(target_channels_usize);
    let mut resampler = LinearResampler::new(source_rate, target_rate);
    let mut frames_to_skip = frames_to_skip;

    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                return Err(EngineError::Decode("audio stream requires a reset".into()));
            }
            Err(err) => {
                return Err(EngineError::Decode(format!("failed to read packet: {err}")));
            }
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(SymphoniaError::DecodeError(_)) | Err(SymphoniaError::IoError(_)) => continue,
            Err(err) => {
                return Err(EngineError::Decode(format!("failed to decode audio: {err}")));
            }
        };
        let spec = *decoded.spec();
        let packet_channels = spec.channels.count().max(1);
        let mut sample_buffer = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        sample_buffer.copy_interleaved_ref(decoded);
        let mapped = map_channels(
            sample_buffer.samples(),
            packet_channels,
            target_channels_usize,
        );
        let frames = mapped.len() / target_channels_usize;
        let skip = frames_to_skip.min(frames as u64) as usize;
        frames_to_skip -= skip as u64;
        let start_sample = skip * target_channels_usize;
        if start_sample >= mapped.len() {
            continue;
        }
        let resampled = resampler.process(&mapped[start_sample..], target_channels_usize);
        push_samples(&resampled, max_samples, shared, stop);
    }
    Ok(())
}

// `ProbeResult.format` is a boxed trait object; a helper keeps borrow scopes simple.
fn probe_format_mut(format: &mut Box<dyn FormatReader>) -> &mut dyn FormatReader {
    format.as_mut()
}

fn seek_target_frames(
    format: &mut dyn FormatReader,
    start_ms: u64,
    track_id: u32,
    codec_params: &CodecParameters,
    source_rate: u32,
) -> Result<u64> {
    if start_ms == 0 {
        return Ok(0);
    }
    let requested = Time::new(start_ms / 1000, (start_ms % 1000) as f64 / 1000.0);
    let seeked = format
        .seek(
            SeekMode::Accurate,
            SeekTo::Time {
                time: requested,
                track_id: Some(track_id),
            },
        )
        .map_err(|err| EngineError::Decode(format!("seek failed: {err}")))?;
    let Some(time_base) = codec_params.time_base else {
        return Ok(0);
    };
    let actual = time_base.calc_time(seeked.actual_ts);
    let actual_ms = actual
        .seconds
        .saturating_mul(1000)
        .saturating_add((actual.frac * 1000.0).round() as u64);
    Ok(start_ms
        .saturating_sub(actual_ms)
        .saturating_mul(u64::from(source_rate))
        / 1000)
}

fn push_samples(
    samples: &[f32],
    max_samples: usize,
    shared: &SharedOutput,
    stop: &AtomicBool,
) {
    let mut offset = 0_usize;
    while offset < samples.len() {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let mut buffer = match shared.buffer.lock() {
            Ok(buffer) => buffer,
            Err(poisoned) => poisoned.into_inner(),
        };
        let space = max_samples.saturating_sub(buffer.len());
        if space == 0 {
            drop(buffer);
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        let take = space.min(samples.len() - offset);
        buffer.extend(&samples[offset..offset + take]);
        offset += take;
    }
}

/// Convert interleaved channels to the output channel count.
pub(crate) fn map_channels(input: &[f32], source_channels: usize, target_channels: usize) -> Vec<f32> {
    if source_channels == 0 || target_channels == 0 || input.is_empty() {
        return Vec::new();
    }
    if source_channels == target_channels {
        return input.to_vec();
    }
    let frames = input.len() / source_channels;
    let mut output = Vec::with_capacity(frames.saturating_mul(target_channels));
    for frame in input.chunks_exact(source_channels) {
        match target_channels {
            1 => {
                let sum: f32 = frame.iter().copied().sum();
                output.push(sum / source_channels as f32);
            }
            2 => {
                let left = frame[0];
                let right = if source_channels > 1 { frame[1] } else { left };
                output.push(left);
                output.push(right);
            }
            target => {
                if source_channels == 1 {
                    for _ in 0..target {
                        output.push(frame[0]);
                    }
                } else {
                    for channel in 0..target {
                        output.push(if channel < source_channels {
                            frame[channel]
                        } else {
                            0.0
                        });
                    }
                }
            }
        }
    }
    output
}

/// Streaming linear-interpolation resampler working on interleaved f32 frames.
pub(crate) struct LinearResampler {
    step: f64,
    position: f64,
    pending: Vec<f32>,
}

impl LinearResampler {
    pub(crate) fn new(source_rate: u32, target_rate: u32) -> Self {
        let step = if target_rate == 0 {
            1.0
        } else {
            f64::from(source_rate.max(1)) / f64::from(target_rate)
        };
        Self {
            step,
            position: 0.0,
            pending: Vec::new(),
        }
    }

    pub(crate) fn process(&mut self, input: &[f32], channels: usize) -> Vec<f32> {
        if channels == 0 || input.is_empty() {
            return Vec::new();
        }
        self.pending.extend_from_slice(input);
        Self::drain_ready(&mut self.pending, &mut self.position, self.step, channels)
    }
}

impl LinearResampler {
    fn drain_ready(
        pending: &mut Vec<f32>,
        position: &mut f64,
        step: f64,
        channels: usize,
    ) -> Vec<f32> {
        let frames = pending.len() / channels;
        if frames < 2 {
            return Vec::new();
        }
        let mut output = Vec::with_capacity(
            ((frames as f64 / step).ceil() as usize + 1).saturating_mul(channels),
        );
        loop {
            let index = position.floor();
            if index < 0.0 {
                break;
            }
            let index = index as usize;
            if index + 1 >= frames {
                break;
            }
            let frac = (*position - index as f64) as f32;
            let base = index * channels;
            for channel in 0..channels {
                let start = pending[base + channel];
                let end = pending[base + channels + channel];
                output.push(start + (end - start) * frac);
            }
            *position += step;
        }
        let keep = (position.floor().max(0.0) as usize).min(frames - 1);
        if keep > 0 {
            pending.drain(..keep * channels);
            *position -= keep as f64;
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn channel_mapping_handles_mono_stereo_and_extra_channels() {
        assert_eq!(map_channels(&[0.5, -0.5], 1, 2), vec![0.5, 0.5, -0.5, -0.5]);
        assert_eq!(map_channels(&[0.5, -0.5], 2, 1), vec![0.0]);
        assert_eq!(
            map_channels(&[0.5, 0.5, 0.5, 0.25, 0.25, 0.25], 3, 2),
            vec![0.5, 0.5, 0.25, 0.25]
        );
    }

    #[test]
    fn resampler_preserves_constant_signal() {
        let mut resampler = LinearResampler::new(8_000, 16_000);
        let input = vec![0.5_f32; 100]; // 100 mono frames at 8 kHz
        let output = resampler.process(&input, 1);
        assert!(output.len() >= 190 && output.len() <= 200);
        assert!(output.iter().all(|sample| (*sample - 0.5).abs() < 1e-4));
    }

    fn write_wav(path: &Path, seconds: f32, sample_rate: u32, channels: u16) {
        let frames = (seconds * sample_rate as f32) as u32;
        let data_len = frames * channels as u32 * 2;
        let mut bytes = Vec::with_capacity(44 + data_len as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * channels as u32 * 2).to_le_bytes());
        bytes.extend_from_slice(&(channels * 2).to_le_bytes());
        bytes.extend_from_slice(&16_u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for frame in 0..frames {
            let value = if (frame / 8) % 2 == 0 { 0.25_f32 } else { -0.25 };
            let sample = (value * i16::MAX as f32) as i16;
            for _ in 0..channels {
                bytes.extend_from_slice(&sample.to_le_bytes());
            }
        }
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn decodes_wav_into_shared_buffer() {
        let dir = std::env::temp_dir().join(format!(
            "x-music-engine-decoder-test-{}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path: PathBuf = dir.join("tone.wav");
        write_wav(&path, 0.25, 8_000, 1);

        let info = probe_audio_info(&path).unwrap();
        assert!(info.duration_ms >= 200 && info.duration_ms <= 300);

        let shared = Arc::new(SharedOutput::new(1.0));
        let stop = Arc::new(AtomicBool::new(false));
        let handle = spawn_decoder(
            path.clone(),
            0,
            48_000,
            2,
            48_000 * 4,
            shared.clone(),
            stop,
        )
        .unwrap();
        for _ in 0..300 {
            if shared.decoder_eof.load(Ordering::Acquire) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        handle.join().unwrap();
        assert!(shared.take_error().is_none());
        let samples: Vec<f32> = shared.buffer.lock().unwrap().iter().copied().collect();
        // 0.25s stereo at 48 kHz = 24_000 samples (allow edge interpolation loss).
        assert!(samples.len() > 22_000 && samples.len() <= 24_100, "len={}", samples.len());
        assert!(samples.iter().any(|sample| sample.abs() > 0.01));
        let _ = fs::remove_dir_all(&dir);
    }
}
