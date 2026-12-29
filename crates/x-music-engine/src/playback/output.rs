use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::thread;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::error::{EngineError, Result};

/// State shared between the manager thread, decoder worker and the realtime
/// audio callback. All fields are lock-free except the sample queue and the
/// rare error slot.
pub(crate) struct SharedOutput {
    pub paused: AtomicBool,
    pub active: AtomicBool,
    /// Current master gain (0.0..=1.0) written by the realtime callback.
    gain_bits: AtomicU32,
    /// Target master gain: configured volume while playing, 0 when paused/stopped.
    gain_target_bits: AtomicU32,
    /// Full-scale fade length in frames (0 disables the master gain ramp).
    gain_ramp_frames: AtomicU64,
    /// True while pausing/stopping: stop consuming samples after fading to zero.
    fade_out_pending: AtomicBool,
    /// Frames consumed by the output callback since the last transport reset.
    pub played_frames: AtomicU64,
    /// Absolute frame offset of the current transport start.
    base_frames: AtomicU64,
    /// Total frames in the current track (0 when unknown).
    duration_frames: AtomicU64,
    /// Fade-in / fade-out length in frames (0 disables fades).
    fade_frames: AtomicU64,
    /// Bumped on every transport reset so stale callbacks cannot update the
    /// new track's position.
    pub generation: AtomicU64,
    pub decoder_eof: AtomicBool,
    pub finished: AtomicBool,
    pub buffer: Mutex<VecDeque<f32>>,
    worker_error: Mutex<Option<String>>,
}

impl SharedOutput {
    pub fn new(volume: f32) -> Self {
        let gain = normalize_gain(volume).to_bits();
        Self {
            paused: AtomicBool::new(false),
            active: AtomicBool::new(false),
            gain_bits: AtomicU32::new(gain),
            gain_target_bits: AtomicU32::new(gain),
            gain_ramp_frames: AtomicU64::new(0),
            fade_out_pending: AtomicBool::new(false),
            played_frames: AtomicU64::new(0),
            base_frames: AtomicU64::new(0),
            duration_frames: AtomicU64::new(0),
            fade_frames: AtomicU64::new(0),
            generation: AtomicU64::new(0),
            decoder_eof: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            buffer: Mutex::new(VecDeque::new()),
            worker_error: Mutex::new(None),
        }
    }

    pub fn gain(&self) -> f32 {
        f32::from_bits(self.gain_bits.load(Ordering::Relaxed))
    }

    pub fn gain_target(&self) -> f32 {
        f32::from_bits(self.gain_target_bits.load(Ordering::Acquire))
    }

    pub fn configure_gain_fade(&self, sample_rate: u32, milliseconds: u64) {
        let frames = u64::from(sample_rate).saturating_mul(milliseconds) / 1000;
        self.gain_ramp_frames.store(frames, Ordering::Relaxed);
    }

    pub fn configure_timing(&self, base_frames: u64, duration_frames: u64, fade_frames: u64) {
        self.base_frames.store(base_frames, Ordering::Relaxed);
        self.duration_frames.store(duration_frames, Ordering::Relaxed);
        self.fade_frames.store(fade_frames, Ordering::Relaxed);
    }

    pub fn set_gain_target(&self, gain: f32) {
        self.fade_out_pending.store(false, Ordering::Release);
        self.gain_target_bits
            .store(normalize_gain(gain).to_bits(), Ordering::Release);
    }

    pub fn begin_fade_out(&self) {
        self.fade_out_pending.store(true, Ordering::Release);
        self.gain_target_bits
            .store(0.0_f32.to_bits(), Ordering::Release);
    }

    pub fn report_error(&self, message: impl Into<String>) {
        if let Ok(mut slot) = self.worker_error.lock() {
            if slot.is_none() {
                *slot = Some(message.into());
            }
        }
        self.decoder_eof.store(true, Ordering::Release);
    }

    pub fn take_error(&self) -> Option<String> {
        self.worker_error
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
    }

    /// Reset transport state. Caller must stop the decoder worker and bump
    /// `generation` before calling this.
    pub fn reset_transport(&self) {
        if let Ok(mut buffer) = self.buffer.lock() {
            buffer.clear();
        }
        self.played_frames.store(0, Ordering::Relaxed);
        self.gain_bits.store(0, Ordering::Relaxed);
        self.gain_target_bits.store(0, Ordering::Release);
        self.fade_out_pending.store(false, Ordering::Release);
        self.decoder_eof.store(false, Ordering::Release);
        self.finished.store(false, Ordering::Release);
        self.paused.store(false, Ordering::Relaxed);
        if let Ok(mut slot) = self.worker_error.lock() {
            *slot = None;
        }
    }
}

fn normalize_gain(gain: f32) -> f32 {
    if gain.is_finite() {
        gain.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Short master fade used to avoid clicks when transport starts/stops/pauses.
pub(crate) const OUTPUT_FADE_MS: u64 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OutputInfo {
    pub sample_rate: u32,
    pub channels: u16,
}

pub(crate) struct OutputDevice {
    pub info: OutputInfo,
    stream_id: u64,
}

impl Drop for OutputDevice {
    fn drop(&mut self) {
        release_stream(self.stream_id);
    }
}

enum AudioHostCommand {
    Create {
        shared: Arc<SharedOutput>,
        reply: mpsc::Sender<Result<(OutputInfo, u64)>>,
    },
    Release {
        stream_id: u64,
    },
}

struct AudioHost {
    commands: mpsc::Sender<AudioHostCommand>,
}

static AUDIO_HOST: OnceLock<std::result::Result<AudioHost, String>> = OnceLock::new();

fn audio_host() -> Result<&'static AudioHost> {
    match AUDIO_HOST.get_or_init(AudioHost::start) {
        Ok(host) => Ok(host),
        Err(message) => Err(EngineError::Audio(message.clone())),
    }
}

impl AudioHost {
    fn start() -> std::result::Result<Self, String> {
        let (commands, receiver) = mpsc::channel();
        thread::Builder::new()
            .name("x-music-audio-host".into())
            .spawn(move || run_audio_host(receiver))
            .map_err(|err| format!("failed to start audio host thread: {err}"))?;
        Ok(Self { commands })
    }
}

fn run_audio_host(receiver: mpsc::Receiver<AudioHostCommand>) {
    let mut streams: HashMap<u64, cpal::Stream> = HashMap::new();
    let mut next_stream_id = 1_u64;
    while let Ok(command) = receiver.recv() {
        match command {
            AudioHostCommand::Create { shared, reply } => {
                let result = build_output_stream_on_host(shared).map(|(info, stream)| {
                    let stream_id = next_stream_id;
                    next_stream_id = next_stream_id.wrapping_add(1);
                    streams.insert(stream_id, stream);
                    (info, stream_id)
                });
                let _ = reply.send(result);
            }
            AudioHostCommand::Release { stream_id } => {
                streams.remove(&stream_id);
            }
        }
    }
}

fn release_stream(stream_id: u64) {
    if let Some(Ok(host)) = AUDIO_HOST.get() {
        let _ = host
            .commands
            .send(AudioHostCommand::Release { stream_id });
    }
}

pub(crate) fn build_output_stream(shared: Arc<SharedOutput>) -> Result<OutputDevice> {
    let host = audio_host()?;
    let (reply, response) = mpsc::channel();
    host.commands
        .send(AudioHostCommand::Create { shared, reply })
        .map_err(|_| EngineError::Audio("audio host is unavailable".into()))?;
    let (info, stream_id) = response
        .recv()
        .map_err(|_| EngineError::Audio("audio host stopped unexpectedly".into()))??;
    Ok(OutputDevice { info, stream_id })
}

/// WASAPI COM objects are apartment-bound; create and release every cpal
/// stream on one dedicated host thread so later engines never reuse an
/// enumerator from a different thread.
fn build_output_stream_on_host(shared: Arc<SharedOutput>) -> Result<(OutputInfo, cpal::Stream)> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| EngineError::Audio("no default audio output device".into()))?;
    let supported = device
        .default_output_config()
        .map_err(|err| EngineError::Audio(format!("failed to query audio output config: {err}")))?;
    let sample_format = supported.sample_format();
    let config = supported.config();
    let info = OutputInfo {
        sample_rate: config.sample_rate.0,
        channels: config.channels,
    };
    if info.sample_rate == 0 || info.channels == 0 {
        return Err(EngineError::Audio(
            "audio output reported an invalid sample rate or channel count".into(),
        ));
    }
    shared.configure_gain_fade(info.sample_rate, OUTPUT_FADE_MS);

    let stream = match sample_format {
        cpal::SampleFormat::I8 => build_typed::<i8>(&device, &config, shared, info.channels)?,
        cpal::SampleFormat::I16 => build_typed::<i16>(&device, &config, shared, info.channels)?,
        cpal::SampleFormat::I32 => build_typed::<i32>(&device, &config, shared, info.channels)?,
        cpal::SampleFormat::I64 => build_typed::<i64>(&device, &config, shared, info.channels)?,
        cpal::SampleFormat::U8 => build_typed::<u8>(&device, &config, shared, info.channels)?,
        cpal::SampleFormat::U16 => build_typed::<u16>(&device, &config, shared, info.channels)?,
        cpal::SampleFormat::U32 => build_typed::<u32>(&device, &config, shared, info.channels)?,
        cpal::SampleFormat::U64 => build_typed::<u64>(&device, &config, shared, info.channels)?,
        cpal::SampleFormat::F32 => build_typed::<f32>(&device, &config, shared, info.channels)?,
        cpal::SampleFormat::F64 => build_typed::<f64>(&device, &config, shared, info.channels)?,
        other => {
            return Err(EngineError::Audio(format!(
                "unsupported audio sample format: {other:?}"
            )))
        }
    };
    stream
        .play()
        .map_err(|err| EngineError::Audio(format!("failed to start audio output stream: {err}")))?;
    Ok((info, stream))
}

fn build_typed<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    shared: Arc<SharedOutput>,
    channels: u16,
) -> Result<cpal::Stream>
where
    T: cpal::SizedSample + cpal::FromSample<f32> + 'static,
{
    let callback_shared = shared.clone();
    let error_shared = shared;
    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [T], _info: &cpal::OutputCallbackInfo| {
                fill_output(data, channels as usize, &callback_shared);
            },
            move |err: cpal::StreamError| {
                error_shared.report_error(format!("audio stream error: {err}"));
            },
            None,
        )
        .map_err(|err| EngineError::Audio(format!("failed to build audio output stream: {err}")))?;
    Ok(stream)
}

/// Fill an interleaved output buffer with silence or queued samples.
pub(crate) fn fill_output<T>(data: &mut [T], channels: usize, shared: &SharedOutput)
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    let zero = <T as cpal::FromSample<f32>>::from_sample_(0.0_f32);
    for sample in data.iter_mut() {
        *sample = zero;
    }
    if channels == 0 || data.is_empty() {
        return;
    }
    if !shared.active.load(Ordering::Acquire) || shared.paused.load(Ordering::Acquire) {
        return;
    }
    let generation = shared.generation.load(Ordering::Acquire);
    let frames = data.len() / channels;
    if frames == 0 {
        return;
    }
    let mut gain = shared.gain();
    let target_gain = shared.gain_target();
    let stop_when_silent = shared.fade_out_pending.load(Ordering::Acquire);
    let ramp_frames = shared.gain_ramp_frames.load(Ordering::Relaxed);
    let gain_step = if ramp_frames > 0 {
        1.0 / ramp_frames as f32
    } else {
        1.0
    };
    if stop_when_silent && gain <= 0.0 && target_gain <= 0.0 {
        return;
    }
    let base_frames = shared.base_frames.load(Ordering::Relaxed);
    let duration_frames = shared.duration_frames.load(Ordering::Relaxed);
    let fade_frames = shared.fade_frames.load(Ordering::Relaxed);
    let already_played = shared.played_frames.load(Ordering::Relaxed);

    let Ok(mut buffer) = shared.buffer.lock() else {
        return;
    };
    let mut consumed = 0_u64;
    let mut offset = 0_usize;
    for _ in 0..frames {
        if buffer.len() < channels {
            break;
        }
        let next_gain = if ramp_frames == 0 {
            target_gain
        } else if gain < target_gain {
            (gain + gain_step).min(target_gain)
        } else if gain > target_gain {
            (gain - gain_step).max(target_gain)
        } else {
            gain
        };
        if stop_when_silent && next_gain <= 0.0 && target_gain <= 0.0 {
            gain = 0.0;
            break;
        }
        gain = next_gain;
        let mut frame_gain = gain;
        if fade_frames > 0 {
            let position = base_frames
                .saturating_add(already_played)
                .saturating_add(consumed);
            if position < fade_frames {
                let t = position as f32 / fade_frames as f32;
                frame_gain *= t * t * (3.0 - 2.0 * t);
            }
            if duration_frames > 0 {
                let fade_start = duration_frames.saturating_sub(fade_frames);
                if position >= fade_start {
                    let remaining = duration_frames.saturating_sub(position);
                    let t = (remaining as f32 / fade_frames as f32).clamp(0.0, 1.0);
                    frame_gain *= t * t * (3.0 - 2.0 * t);
                }
            }
        }
        for channel in 0..channels {
            let value = buffer.pop_front().unwrap_or(0.0) * frame_gain;
            data[offset + channel] = <T as cpal::FromSample<f32>>::from_sample_(value);
        }
        offset += channels;
        consumed += 1;
    }
    if consumed == 0 && target_gain <= 0.0 {
        gain = 0.0;
    }
    shared.gain_bits.store(gain.to_bits(), Ordering::Relaxed);
    let empty = buffer.is_empty();
    drop(buffer);

    if generation == shared.generation.load(Ordering::Acquire) {
        if consumed > 0 {
            shared
                .played_frames
                .fetch_add(consumed, Ordering::Relaxed);
        }
        if empty && shared.decoder_eof.load(Ordering::Acquire) {
            shared.finished.store(true, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_requests_from_multiple_threads_share_one_audio_host() {
        let handles = (0..3)
            .map(|_| {
                thread::spawn(|| {
                    let shared = Arc::new(SharedOutput::new(0.0));
                    build_output_stream(shared).map(|device| device.info)
                })
            })
            .collect::<Vec<_>>();
        for handle in handles {
            match handle.join().unwrap() {
                Ok(info) => {
                    assert!(info.sample_rate > 0);
                    assert!(info.channels > 0);
                }
                Err(EngineError::Audio(message)) => assert!(!message.is_empty()),
                Err(other) => panic!("unexpected audio output error: {other}"),
            }
        }
    }

    #[test]
    fn inactive_output_is_silent() {
        let shared = SharedOutput::new(0.8);
        shared.buffer.lock().unwrap().extend([0.5_f32, 0.5]);
        let mut data = [1.0_f32; 4];
        fill_output(&mut data, 2, &shared);
        assert_eq!(data, [0.0; 4]);
        assert_eq!(shared.played_frames.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn consumes_frames_applies_volume_and_marks_finished() {
        let shared = SharedOutput::new(0.5);
        shared.active.store(true, Ordering::Release);
        shared.decoder_eof.store(true, Ordering::Release);
        shared.buffer.lock().unwrap().extend([0.8_f32, -0.4]);
        let mut data = [9.0_f32; 4];
        fill_output(&mut data, 2, &shared);
        assert!((data[0] - 0.4).abs() < 1e-6);
        assert!((data[1] + 0.2).abs() < 1e-6);
        assert_eq!(data[2], 0.0);
        assert_eq!(data[3], 0.0);
        assert_eq!(shared.played_frames.load(Ordering::Relaxed), 1);
        assert!(shared.finished.load(Ordering::Acquire));
    }

    #[test]
    fn paused_leaves_buffer_and_position_untouched() {
        let shared = SharedOutput::new(1.0);
        shared.active.store(true, Ordering::Release);
        shared.paused.store(true, Ordering::Release);
        shared.buffer.lock().unwrap().extend([0.3_f32, 0.3]);
        let mut data = [1.0_f32; 2];
        fill_output(&mut data, 2, &shared);
        assert_eq!(data, [0.0; 2]);
        assert_eq!(shared.buffer.lock().unwrap().len(), 2);
        assert_eq!(shared.played_frames.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn fade_envelope_ramps_in_and_out() {
        let shared = SharedOutput::new(1.0);
        shared.active.store(true, Ordering::Release);
        shared.configure_timing(0, 8, 4);
        shared.buffer.lock().unwrap().extend([1.0_f32; 8]);
        let mut data = [0.0_f32; 8];
        fill_output(&mut data, 1, &shared);
        assert!(data[0].abs() < 1e-6);
        assert!(data[1] > 0.0 && data[1] < 1.0);
        assert!((data[4] - 1.0).abs() < 1e-6);
        assert!(data[6] > 0.0 && data[6] < 1.0);
        assert!(data[7] > 0.0 && data[7] < data[6]);
    }

    #[test]
    fn fade_out_accounts_for_transport_base_offset() {
        let shared = SharedOutput::new(1.0);
        shared.active.store(true, Ordering::Release);
        shared.configure_timing(6, 8, 4);
        shared.buffer.lock().unwrap().extend([1.0_f32; 2]);
        let mut data = [0.0_f32; 2];
        fill_output(&mut data, 1, &shared);
        assert!(data[0] > 0.0 && data[0] < 1.0);
        assert!(data[1] < data[0]);
    }

    #[test]
    fn master_gain_ramps_up_to_volume_and_back_down_to_silence() {
        let shared = SharedOutput::new(0.6);
        shared.configure_gain_fade(1_000, 4);
        shared.reset_transport();
        shared.set_gain_target(0.6);
        shared.active.store(true, Ordering::Release);
        shared.buffer.lock().unwrap().extend([1.0_f32; 8]);

        let mut fade_in = [0.0_f32; 8];
        fill_output(&mut fade_in, 1, &shared);
        assert!(fade_in[0] > 0.0 && fade_in[0] < 0.6);
        for pair in fade_in[..4].windows(2) {
            assert!(pair[1] >= pair[0]);
        }
        assert!((fade_in[3] - 0.6).abs() < 1e-6);
        assert!((fade_in[7] - 0.6).abs() < 1e-6);

        shared.begin_fade_out();
        shared.buffer.lock().unwrap().extend([1.0_f32; 8]);
        let mut fade_out = [0.0_f32; 8];
        fill_output(&mut fade_out, 1, &shared);
        assert!(fade_out[0] > 0.0 && fade_out[0] < 0.6);
        for pair in fade_out.windows(2) {
            assert!(pair[1] <= pair[0]);
        }
        assert!(fade_out[7].abs() < 1e-6);
        assert!(shared.gain().abs() < 1e-6);
        assert_eq!(shared.buffer.lock().unwrap().len(), 6);
    }

    #[test]
    fn zero_volume_still_consumes_frames_and_advances_playback() {
        let shared = SharedOutput::new(0.0);
        shared.reset_transport();
        shared.set_gain_target(0.0);
        shared.active.store(true, Ordering::Release);
        shared.decoder_eof.store(true, Ordering::Release);
        shared.buffer.lock().unwrap().extend([0.8_f32; 4]);

        let mut data = [1.0_f32; 4];
        fill_output(&mut data, 1, &shared);

        assert_eq!(data, [0.0; 4]);
        assert!(shared.buffer.lock().unwrap().is_empty());
        assert_eq!(shared.played_frames.load(Ordering::Relaxed), 4);
        assert!(shared.finished.load(Ordering::Acquire));
    }

    #[test]
    fn fade_in_continues_across_audio_callbacks() {
        let shared = SharedOutput::new(1.0);
        shared.active.store(true, Ordering::Release);
        shared.configure_timing(0, 100, 10);
        shared.buffer.lock().unwrap().extend([1.0_f32; 4]);

        let mut first = [0.0_f32; 2];
        fill_output(&mut first, 1, &shared);
        let mut second = [0.0_f32; 2];
        fill_output(&mut second, 1, &shared);

        assert!(first[0].abs() < 1e-6);
        assert!(first[1] > first[0]);
        assert!(
            second[0] > first[1],
            "fade-in must not reset at the next callback: {first:?} -> {second:?}"
        );
        assert!(second[1] > second[0]);
    }
}
