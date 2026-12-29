use std::fs::{self, File};
use std::io::BufReader;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use lofty::file::AudioFile;
use symphonia::core::codecs::audio::AudioCodecParameters;
use symphonia::core::codecs::audio::well_known::CODEC_ID_OPUS;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatReader, SeekMode, SeekTo};
use symphonia::core::units::{Time, TimeBase};

use super::output::SharedOutput;
use crate::error::{EngineError, Result};
use crate::library::MediaFormat;
use crate::media_probe;
use crate::stream::StreamWait;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AudioInfo {
    pub sample_rate: u32,
    pub channels: u16,
    pub duration_ms: u64,
}

/// Read duration and basic stream properties without decoding audio.
pub(crate) fn probe_audio_info(path: &Path) -> Result<AudioInfo> {
    match MediaFormat::from_path(path) {
        Some(MediaFormat::Ape) => {
            let file = File::open(path)?;
            let decoder = ape_decoder::ApeDecoder::new(BufReader::new(file)).map_err(|err| {
                EngineError::Metadata(format!("failed to read '{}': {err}", path.display()))
            })?;
            let info = decoder.info();
            return Ok(AudioInfo {
                sample_rate: info.sample_rate,
                channels: info.channels,
                duration_ms: info.duration_ms,
            });
        }
        Some(MediaFormat::WavPack) => {
            return probe_wavpack_info(path);
        }
        _ => {}
    }

    if let Ok(info) = probe_with_lofty(path) {
        return Ok(info);
    }
    if let Ok(format) = media_probe::open_symphonia_format(path)
        && let Ok(track) = media_probe::inspect_symphonia_track(format.as_ref())
    {
        return Ok(AudioInfo {
            sample_rate: track.codec_params.sample_rate.unwrap_or(0),
            channels: track
                .codec_params
                .channels
                .as_ref()
                .map(|channels| channels.count().min(usize::from(u16::MAX)) as u16)
                .unwrap_or(0),
            duration_ms: track.duration_ms.unwrap_or(0),
        });
    }
    Err(EngineError::Metadata(format!(
        "failed to probe audio metadata: {}",
        path.display()
    )))
}

fn probe_with_lofty(path: &Path) -> Result<AudioInfo> {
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

fn probe_wavpack_info(path: &Path) -> Result<AudioInfo> {
    let bytes = fs::read(path)?;
    let index = oxideav_wavpack::StreamIndex::scan(&bytes)
        .map_err(|err| EngineError::Metadata(format!("failed to probe WavPack: {err}")))?;
    let sample_rate = oxideav_wavpack::stream_sample_rate(&bytes)
        .map_err(|err| EngineError::Metadata(format!("failed to probe WavPack: {err}")))?
        .unwrap_or(0);
    let duration_ms = if sample_rate > 0 {
        index
            .frame_count()
            .saturating_mul(1000)
            .checked_div(u64::from(sample_rate))
            .unwrap_or(0)
    } else {
        0
    };
    let channels = u16::try_from(index.channels()).unwrap_or(0);
    let channels = if channels > 0 {
        channels
    } else {
        oxideav_wavpack::stream_channel_geometry(&bytes)
            .ok()
            .flatten()
            .map(|geometry| geometry.channels)
            .or_else(|| {
                oxideav_wavpack::stream_channel_info(&bytes)
                    .ok()
                    .flatten()
                    .map(|info| u16::from(info.count))
            })
            .unwrap_or(0)
    };
    Ok(AudioInfo {
        sample_rate,
        channels,
        duration_ms,
    })
}

/// Read stream properties from Symphonia without modifying the file, for
/// containers whose tags do not carry complete audio parameters.
pub(crate) fn probe_symphonia_info(path: &Path) -> Result<AudioInfo> {
    let format = media_probe::open_symphonia_format(path)?;
    let track = media_probe::inspect_symphonia_track(format.as_ref())?;
    Ok(AudioInfo {
        sample_rate: track.codec_params.sample_rate.unwrap_or(0),
        channels: track
            .codec_params
            .channels
            .as_ref()
            .map(|channels| channels.count().min(usize::from(u16::MAX)) as u16)
            .unwrap_or(0),
        duration_ms: track.duration_ms.unwrap_or(0),
    })
}

pub(crate) fn spawn_decoder(
    path: std::path::PathBuf,
    start_ms: u64,
    play_duration_ms: Option<u64>,
    target_rate: u32,
    target_channels: u16,
    max_buffered_frames: usize,
    shared: Arc<SharedOutput>,
    stop: Arc<AtomicBool>,
    stream: Option<StreamWait>,
) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("x-music-decoder".into())
        .spawn(move || {
            let result = decode_into_shared(
                &path,
                start_ms,
                play_duration_ms,
                target_rate,
                target_channels,
                max_buffered_frames,
                stream,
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
    play_duration_ms: Option<u64>,
    target_rate: u32,
    target_channels: u16,
    max_buffered_frames: usize,
    stream: Option<StreamWait>,
    shared: &SharedOutput,
    stop: &Arc<AtomicBool>,
) -> Result<()> {
    match MediaFormat::from_path(path) {
        Some(MediaFormat::Ape)
        | Some(MediaFormat::WavPack)
        | Some(MediaFormat::Musepack) => {
            if let Some(stream) = &stream {
                if !stream.wait_until_finished(stop.as_ref()) {
                    if stream.is_failed() {
                        return Err(EngineError::Decode("audio download failed".into()));
                    }
                    return Ok(());
                }
            }
            match MediaFormat::from_path(path) {
                Some(MediaFormat::Ape) => decode_ape_into_shared(
                    path,
                    start_ms,
                    play_duration_ms,
                    target_rate,
                    target_channels,
                    max_buffered_frames,
                    shared,
                    stop.as_ref(),
                ),
                Some(MediaFormat::WavPack) => decode_wavpack_into_shared(
                    path,
                    start_ms,
                    play_duration_ms,
                    target_rate,
                    target_channels,
                    max_buffered_frames,
                    shared,
                    stop.as_ref(),
                ),
                _ => decode_musepack_into_shared(
                    path,
                    start_ms,
                    play_duration_ms,
                    target_rate,
                    target_channels,
                    max_buffered_frames,
                    shared,
                    stop.as_ref(),
                ),
            }
        }
        _ => decode_symphonia_into_shared(
            path,
            start_ms,
            play_duration_ms,
            target_rate,
            target_channels,
            max_buffered_frames,
            stream,
            shared,
            stop,
        ),
    }
}

fn decode_symphonia_into_shared(
    path: &Path,
    start_ms: u64,
    play_duration_ms: Option<u64>,
    target_rate: u32,
    target_channels: u16,
    max_buffered_frames: usize,
    stream: Option<StreamWait>,
    shared: &SharedOutput,
    stop: &Arc<AtomicBool>,
) -> Result<()> {
    let mut format = match stream {
        Some(stream) => media_probe::open_symphonia_format_streaming(path, stream, stop.clone())?,
        None => media_probe::open_symphonia_format(path)?,
    };
    let track_info = media_probe::inspect_symphonia_track(format.as_ref())?;
    let track_id = track_info.track_id;
    let track_time_base = track_info.time_base;
    let track_delay = track_info.delay;
    let codec_params = track_info.codec_params;

    let mut decoder = media_probe::symphonia_codecs()
        .make_audio_decoder(&codec_params, &media_probe::decoder_options())
        .map_err(|err| EngineError::Decode(format!("failed to create decoder: {err}")))?;
    let source_rate = decoder
        .codec_params()
        .sample_rate
        .or(codec_params.sample_rate)
        .unwrap_or(target_rate)
        .max(1);
    let effective_time_base =
        track_time_base.or_else(|| TimeBase::try_from_recip(source_rate));
    let mut frames_to_skip = seek_target_frames(
        format.as_mut(),
        start_ms,
        track_id,
        effective_time_base,
        source_rate,
    )?;
    decoder.reset();

    let opus_pre_skip_48k = if codec_params.codec == CODEC_ID_OPUS && track_delay.is_none() {
        opus_pre_skip_48k(&codec_params)
    } else {
        0
    };
    let target_channels_usize = usize::from(target_channels.max(1));
    let max_samples = max_buffered_frames
        .max(1)
        .saturating_mul(target_channels_usize);
    let mut resampler: Option<LinearResampler> = None;
    let mut remaining_frames = play_duration_ms
        .map(|duration| duration.saturating_mul(u64::from(target_rate)) / 1000);
    let mut first_packet = true;

    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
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
        if packet.track_id != track_id {
            continue;
        }
        let (packet_rate, packet_channels, frames, mut samples) = {
            let decoded = match decoder.decode(&packet) {
                Ok(decoded) => decoded,
                Err(SymphoniaError::DecodeError(_)) | Err(SymphoniaError::IoError(_)) => continue,
                Err(err) => {
                    return Err(EngineError::Decode(format!("failed to decode audio: {err}")));
                }
            };
            let frames = decoded.frames();
            let packet_rate = decoded.spec().rate().max(1);
            let packet_channels = decoded.spec().channels().count().max(1);
            let mut samples = vec![0.0_f32; decoded.samples_interleaved()];
            decoded.copy_to_slice_interleaved(&mut samples);
            (packet_rate, packet_channels, frames, samples)
        };
        if frames == 0 {
            first_packet = false;
            continue;
        }
        let trim_start_frames = if first_packet
            && opus_pre_skip_48k > 0
            && packet.trim_start.is_zero()
        {
            (opus_pre_skip_48k.saturating_mul(u64::from(packet_rate)) / 48_000) as usize
        } else {
            media_probe::frames_for_duration(effective_time_base, packet.trim_start, packet_rate)
        };
        let trim_end_frames =
            media_probe::frames_for_duration(effective_time_base, packet.trim_end, packet_rate);
        first_packet = false;

        let start_frame = trim_start_frames.min(frames);
        let end_frame = frames.saturating_sub(trim_end_frames).max(start_frame);
        let trimmed = &samples[start_frame * packet_channels..end_frame * packet_channels];
        if trimmed.is_empty() {
            continue;
        }
        let mapped = map_channels(trimmed, packet_channels, target_channels_usize);
        let mapped_frames = mapped.len() / target_channels_usize;
        let skip = frames_to_skip.min(mapped_frames as u64) as usize;
        frames_to_skip -= skip as u64;
        if skip >= mapped_frames {
            continue;
        }
        let resampler = resampler.get_or_insert_with(|| LinearResampler::new(packet_rate, target_rate));
        let mut resampled = resampler.process(&mapped[skip * target_channels_usize..], target_channels_usize);
        if let Some(limit) = remaining_frames.as_mut() {
            if *limit == 0 {
                break;
            }
            let frames_ready = resampled.len() / target_channels_usize;
            let take = (*limit as usize).min(frames_ready);
            resampled.truncate(take.saturating_mul(target_channels_usize));
            *limit -= take as u64;
        }
        push_samples(&resampled, max_samples, shared, stop);
        if remaining_frames == Some(0) {
            break;
        }
        samples.clear();
    }
    Ok(())
}

fn decode_wavpack_into_shared(
    path: &Path,
    start_ms: u64,
    play_duration_ms: Option<u64>,
    target_rate: u32,
    target_channels: u16,
    max_buffered_frames: usize,
    shared: &SharedOutput,
    stop: &AtomicBool,
) -> Result<()> {
    let bytes = fs::read(path).map_err(|err| {
        EngineError::Decode(format!("failed to read '{}': {err}", path.display()))
    })?;
    let first = oxideav_wavpack::first_audio_block(&bytes)
        .map_err(|err| EngineError::Decode(format!("failed to probe WavPack audio: {err}")))?
        .ok_or_else(|| EngineError::Decode("WavPack stream has no audio blocks".into()))?;
    if first.is_dsd() {
        return Err(EngineError::Decode(
            "WavPack DSD streams are not supported for PCM playback".into(),
        ));
    }
    let is_float = first.is_float();
    let bits_per_sample = u32::from(first.header().flags.bytes_per_sample()) * 8;
    let source_rate = oxideav_wavpack::stream_sample_rate(&bytes)
        .map_err(|err| EngineError::Decode(format!("failed to probe WavPack audio: {err}")))?
        .filter(|rate| *rate > 0)
        .ok_or_else(|| EngineError::Decode("WavPack stream has no sample rate".into()))?;
    let correction_path = path.with_extension("wvc");
    let correction = fs::read(&correction_path).ok();
    let mut reader = match correction.as_deref() {
        Some(correction) => oxideav_wavpack::StreamReader::new_with_correction(&bytes, correction),
        None => oxideav_wavpack::StreamReader::new(&bytes),
    }
    .map_err(|err| EngineError::Decode(format!("failed to index WavPack audio: {err}")))?;
    let source_channels = reader.channels().max(1);
    let start_frame = start_ms.saturating_mul(u64::from(source_rate)) / 1000;
    reader
        .seek(start_frame)
        .map_err(|err| EngineError::Decode(format!("failed to seek WavPack audio: {err}")))?;

    let target_channels_usize = usize::from(target_channels.max(1));
    let max_samples = max_buffered_frames
        .max(1)
        .saturating_mul(target_channels_usize);
    let mut resampler = LinearResampler::new(source_rate, target_rate);
    let mut remaining_frames = play_duration_ms
        .map(|duration| duration.saturating_mul(u64::from(target_rate)) / 1000);
    let scale = wavpack_sample_scale(bits_per_sample);

    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        let chunk = reader
            .read_frames(8192)
            .map_err(|err| EngineError::Decode(format!("failed to decode WavPack audio: {err}")))?;
        if chunk.is_empty() {
            break;
        }
        let samples: Vec<f32> = if is_float {
            chunk
                .iter()
                .map(|bits| f32::from_bits(*bits as u32))
                .collect()
        } else {
            chunk
                .iter()
                .map(|sample| (*sample as f32 / scale).clamp(-1.0, 1.0))
                .collect()
        };
        let mapped = map_channels(&samples, source_channels, target_channels_usize);
        let mut resampled = resampler.process(&mapped, target_channels_usize);
        if let Some(limit) = remaining_frames.as_mut() {
            if *limit == 0 {
                break;
            }
            let frames_ready = resampled.len() / target_channels_usize;
            let take = (*limit as usize).min(frames_ready);
            resampled.truncate(take.saturating_mul(target_channels_usize));
            *limit -= take as u64;
        }
        push_samples(&resampled, max_samples, shared, stop);
        if remaining_frames == Some(0) {
            break;
        }
    }
    Ok(())
}

fn wavpack_sample_scale(bits_per_sample: u32) -> f32 {
    match bits_per_sample {
        8 => 128.0,
        16 => 32_768.0,
        24 => 8_388_608.0,
        32 => 2_147_483_648.0,
        other => 2_f32.powi(other.saturating_sub(1).min(31) as i32),
    }
}

fn decode_musepack_into_shared(
    path: &Path,
    start_ms: u64,
    play_duration_ms: Option<u64>,
    target_rate: u32,
    target_channels: u16,
    max_buffered_frames: usize,
    shared: &SharedOutput,
    stop: &AtomicBool,
) -> Result<()> {
    let bytes = fs::read(path).map_err(|err| {
        EngineError::Decode(format!("failed to read '{}': {err}", path.display()))
    })?;
    let decoded = oxideav_musepack::mpc_decode::decode_mpc_stream_tagged(&bytes)
        .map_err(|err| EngineError::Decode(format!("failed to decode Musepack audio: {err}")))?;
    let source_rate = decoded
        .sample_rate_hz()
        .filter(|rate| *rate > 0)
        .ok_or_else(|| EngineError::Decode("Musepack stream has no sample rate".into()))?;
    let source_channels = usize::from(decoded.channels()).max(1);
    let pcm = decoded.pcm();
    let total_frames = pcm.len() / source_channels;
    let start_frame = (start_ms.saturating_mul(u64::from(source_rate)) / 1000)
        .min(total_frames as u64) as usize;
    let end_frame = play_duration_ms
        .map(|duration| {
            let frames = duration.saturating_mul(u64::from(source_rate)) / 1000;
            start_frame
                .saturating_add(frames as usize)
                .min(total_frames)
        })
        .unwrap_or(total_frames);

    let target_channels_usize = usize::from(target_channels.max(1));
    let max_samples = max_buffered_frames
        .max(1)
        .saturating_mul(target_channels_usize);
    let mut resampler = LinearResampler::new(source_rate, target_rate);
    let mut remaining_frames = play_duration_ms
        .map(|duration| duration.saturating_mul(u64::from(target_rate)) / 1000);
    let mut cursor = start_frame;

    while cursor < end_frame {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        let frames = 8192.min(end_frame - cursor);
        let slice = &pcm[cursor * source_channels..(cursor + frames) * source_channels];
        let samples: Vec<f32> = slice
            .iter()
            .map(|sample| (*sample / 32_768.0) as f32)
            .collect();
        let mapped = map_channels(&samples, source_channels, target_channels_usize);
        let mut resampled = resampler.process(&mapped, target_channels_usize);
        if let Some(limit) = remaining_frames.as_mut() {
            if *limit == 0 {
                break;
            }
            let frames_ready = resampled.len() / target_channels_usize;
            let take = (*limit as usize).min(frames_ready);
            resampled.truncate(take.saturating_mul(target_channels_usize));
            *limit -= take as u64;
        }
        push_samples(&resampled, max_samples, shared, stop);
        cursor += frames;
        if remaining_frames == Some(0) {
            break;
        }
    }
    Ok(())
}

fn decode_ape_into_shared(
    path: &Path,
    start_ms: u64,
    play_duration_ms: Option<u64>,
    target_rate: u32,
    target_channels: u16,
    max_buffered_frames: usize,
    shared: &SharedOutput,
    stop: &AtomicBool,
) -> Result<()> {
    let file = File::open(path)
        .map_err(|err| EngineError::Decode(format!("failed to open '{}': {err}", path.display())))?;
    let mut decoder = ape_decoder::ApeDecoder::new(BufReader::new(file))
        .map_err(|err| EngineError::Decode(format!("failed to probe APE audio: {err}")))?;
    let info = decoder.info().clone();
    let source_rate = info.sample_rate.max(1);
    let source_channels = usize::from(info.channels.max(1));
    let block_align = usize::from(info.block_align).max(1);
    let start_sample = start_ms.saturating_mul(u64::from(source_rate)) / 1000;
    let pos = decoder
        .seek(start_sample)
        .map_err(|err| EngineError::Decode(format!("failed to seek APE audio: {err}")))?;
    let target_channels_usize = usize::from(target_channels.max(1));
    let max_samples = max_buffered_frames
        .max(1)
        .saturating_mul(target_channels_usize);
    let mut resampler = LinearResampler::new(source_rate, target_rate);
    let mut remaining_frames = play_duration_ms
        .map(|duration| duration.saturating_mul(u64::from(target_rate)) / 1000);

    for frame_index in pos.frame_index..info.total_frames {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        let frame = decoder
            .decode_frame(frame_index)
            .map_err(|err| EngineError::Decode(format!("failed to decode APE frame: {err}")))?;
        let skip_samples = if frame_index == pos.frame_index {
            pos.skip_samples as usize
        } else {
            0
        };
        let skip_bytes = skip_samples.saturating_mul(block_align);
        if skip_bytes >= frame.len() {
            continue;
        }
        let samples = ape_pcm_bytes_to_f32(
            &frame[skip_bytes..],
            info.bits_per_sample,
        )?;
        let mapped = map_channels(&samples, source_channels, target_channels_usize);
        let mut resampled = resampler.process(&mapped, target_channels_usize);
        if let Some(limit) = remaining_frames.as_mut() {
            if *limit == 0 {
                break;
            }
            let frames_ready = resampled.len() / target_channels_usize;
            let take = (*limit as usize).min(frames_ready);
            resampled.truncate(take.saturating_mul(target_channels_usize));
            *limit -= take as u64;
        }
        push_samples(&resampled, max_samples, shared, stop);
        if remaining_frames == Some(0) {
            break;
        }
    }
    Ok(())
}

fn ape_pcm_bytes_to_f32(bytes: &[u8], bits_per_sample: u16) -> Result<Vec<f32>> {
    let sample_bytes = usize::from(bits_per_sample.max(8) / 8);
    if sample_bytes == 0 {
        return Ok(Vec::new());
    }
    let mut samples = Vec::with_capacity(bytes.len() / sample_bytes);
    match bits_per_sample {
        8 => {
            samples.extend(bytes.iter().map(|value| (f32::from(*value) - 128.0) / 128.0));
        }
        16 => {
            for chunk in bytes.chunks_exact(2) {
                let value = i16::from_le_bytes([chunk[0], chunk[1]]);
                samples.push(f32::from(value) / 32_768.0);
            }
        }
        24 => {
            for chunk in bytes.chunks_exact(3) {
                let raw = i32::from(chunk[0])
                    | (i32::from(chunk[1]) << 8)
                    | (i32::from(chunk[2]) << 16);
                let value = if raw & 0x0080_0000 != 0 {
                    raw | !0x00ff_ffff
                } else {
                    raw
                };
                samples.push(value as f32 / 8_388_608.0);
            }
        }
        32 => {
            for chunk in bytes.chunks_exact(4) {
                let value = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                samples.push(value as f32 / 2_147_483_648.0);
            }
        }
        other => {
            return Err(EngineError::Decode(format!(
                "unsupported APE bit depth: {other}"
            )));
        }
    }
    Ok(samples)
}

fn opus_pre_skip_48k(params: &AudioCodecParameters) -> u64 {
    let Some(extra_data) = params.extra_data.as_deref() else {
        return 0;
    };
    if extra_data.len() < 12 || &extra_data[..8] != b"OpusHead" {
        return 0;
    }
    u64::from(u16::from_le_bytes([extra_data[10], extra_data[11]]))
}

fn seek_target_frames(
    format: &mut dyn FormatReader,
    start_ms: u64,
    track_id: u32,
    time_base: Option<TimeBase>,
    source_rate: u32,
) -> Result<u64> {
    if start_ms == 0 {
        return Ok(0);
    }
    let requested = Time::try_new(
        (start_ms / 1000).min(i64::MAX as u64) as i64,
        ((start_ms % 1000) * 1_000_000) as u32,
    )
    .ok_or_else(|| EngineError::Decode("invalid seek position".into()))?;
    let seeked = format
        .seek(
            SeekMode::Accurate,
            SeekTo::Time {
                time: requested,
                track_id: Some(track_id),
            },
        )
        .map_err(|err| EngineError::Decode(format!("seek failed: {err}")))?;
    let Some(time_base) = time_base else {
        return Ok(0);
    };
    let actual_ms = time_base
        .calc_time(seeked.actual_ts)
        .map(media_probe::time_to_ms)
        .unwrap_or(0);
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
                let (left, right) = if source_channels == 1 {
                    (frame[0], frame[0])
                } else if source_channels == 2 {
                    (frame[0], frame[1])
                } else if source_channels == 3 {
                    let center = frame[2] * std::f32::consts::FRAC_1_SQRT_2;
                    ((frame[0] + center) * 0.707, (frame[1] + center) * 0.707)
                } else if source_channels == 4 {
                    (
                        (frame[0] + frame[2]) * 0.707,
                        (frame[1] + frame[3]) * 0.707,
                    )
                } else if source_channels == 5 {
                    let center = frame[2] * 0.707;
                    (
                        (frame[0] + center + frame[3] * 0.707) * 0.6,
                        (frame[1] + center + frame[4] * 0.707) * 0.6,
                    )
                } else {
                    // Common 5.1 layout: L, R, C, LFE, SL, SR.
                    let center = frame[2] * 0.707;
                    let lfe = frame[3] * 0.5;
                    (
                        (frame[0] + center + lfe + frame[4] * 0.707) * 0.5,
                        (frame[1] + center + lfe + frame[5] * 0.707) * 0.5,
                    )
                };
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
        let stereo = map_channels(&[0.5, 0.5, 0.5, 0.25, 0.25, 0.25], 3, 2);
        assert_eq!(stereo.len(), 4);
        assert!((stereo[0] - 0.603_462_3).abs() < 1e-6);
        assert!((stereo[1] - 0.603_462_3).abs() < 1e-6);
        assert!((stereo[2] - 0.301_731_14).abs() < 1e-6);
        assert!((stereo[3] - 0.301_731_14).abs() < 1e-6);

        // A center-only 5.1 signal must still be audible after downmix instead
        // of dropping channels 2..5.
        let center_only = map_channels(&[0.0, 0.0, 1.0, 0.0, 0.0, 0.0], 6, 2);
        assert!(center_only[0] > 0.3 && center_only[1] > 0.3);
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
            None,
            48_000,
            2,
            48_000 * 4,
            shared.clone(),
            stop,
            None,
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

    #[test]
    fn streaming_decoder_waits_for_growing_file_to_complete() {
        use std::io::Write as _;

        let dir = std::env::temp_dir().join(format!(
            "x-music-engine-streaming-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let full_path = dir.join("full.wav");
        write_wav(&full_path, 0.5, 8_000, 1);
        let full = fs::read(&full_path).unwrap();
        let split = 44 + (full.len() - 44) / 2;
        let path = dir.join("stream.wav");
        fs::write(&path, &full[..split]).unwrap();

        let stream = StreamWait::new();
        let shared = Arc::new(SharedOutput::new(1.0));
        let stop = Arc::new(AtomicBool::new(false));
        let handle = spawn_decoder(
            path.clone(),
            0,
            None,
            48_000,
            2,
            48_000 * 4,
            shared.clone(),
            stop,
            Some(stream.clone()),
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert!(!shared.decoder_eof.load(Ordering::Acquire));

        let mut file = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(&full[split..]).unwrap();
        file.flush().unwrap();
        drop(file);
        stream.complete();
        for _ in 0..500 {
            if shared.decoder_eof.load(Ordering::Acquire) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        handle.join().unwrap();
        assert!(shared.take_error().is_none());
        let samples = shared.buffer.lock().unwrap().len();
        assert!(samples > 45_000 && samples <= 48_100, "len={samples}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ape_pcm_conversion_handles_supported_bit_depths() {
        let eight = ape_pcm_bytes_to_f32(&[0, 128, 255], 8).unwrap();
        assert_eq!(eight.len(), 3);
        assert!((eight[0] + 1.0).abs() < 1e-6);
        assert!(eight[1].abs() < 1e-6);
        assert!((eight[2] - 127.0 / 128.0).abs() < 1e-6);

        let sixteen = ape_pcm_bytes_to_f32(&[0x00, 0x80, 0x00, 0x00, 0xff, 0x7f], 16).unwrap();
        assert_eq!(sixteen[0], -1.0);
        assert_eq!(sixteen[1], 0.0);
        assert!((sixteen[2] - 32_767.0 / 32_768.0).abs() < 1e-6);

        let twenty_four = ape_pcm_bytes_to_f32(&[0xff, 0xff, 0xff, 0x00, 0x00, 0x80], 24).unwrap();
        assert_eq!(twenty_four[0], -1.0 / 8_388_608.0);
        assert_eq!(twenty_four[1], -1.0);

        let thirty_two = ape_pcm_bytes_to_f32(&[0, 0, 0, 0x80, 0xff, 0xff, 0xff, 0x7f], 32).unwrap();
        assert_eq!(thirty_two[0], -1.0);
        assert!((thirty_two[1] - (2_147_483_647.0 / 2_147_483_648.0)).abs() < 1e-6);

        assert!(ape_pcm_bytes_to_f32(&[0; 2], 12).is_err());
    }
}
