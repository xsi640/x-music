mod decoder;
mod output;
mod queue;

pub use queue::RepeatMode;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use decoder::probe_audio_info;
pub(crate) use decoder::{probe_audio_info as probe_audio_stream_info, probe_symphonia_info};
use output::{OUTPUT_FADE_MS, OutputDevice, OutputInfo, SharedOutput, build_output_stream};
use queue::QueueState;

use crate::error::{EngineError, Result};
use crate::stream::StreamWait;

const DEFAULT_VOLUME: f32 = 0.8;
const TICK_INTERVAL: Duration = Duration::from_millis(10);

/// Whether enough of a (possibly growing) file exists to probe playback.
pub fn can_probe_audio(path: &Path) -> bool {
    probe_audio_info(path).is_ok()
}
const OUTPUT_FADE_TIMEOUT_MS: u64 = OUTPUT_FADE_MS + 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackState {
    Stopped,
    Playing,
    Paused,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerSnapshot {
    pub state: PlaybackState,
    pub current_path: Option<PathBuf>,
    pub range_start_ms: u64,
    pub queue: Vec<PathBuf>,
    pub current_index: Option<usize>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub repeat: RepeatMode,
    pub shuffle: bool,
}

impl PlayerSnapshot {
    pub fn progress(&self) -> f32 {
        if self.duration_ms == 0 {
            0.0
        } else {
            (self.position_ms.min(self.duration_ms) as f32 / self.duration_ms as f32).clamp(0.0, 1.0)
        }
    }

    fn initial(volume: f32) -> Self {
        Self {
            state: PlaybackState::Stopped,
            current_path: None,
            range_start_ms: 0,
            queue: Vec::new(),
            current_index: None,
            position_ms: 0,
            duration_ms: 0,
            volume,
            repeat: RepeatMode::Off,
            shuffle: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayerCommand {
    SetQueue {
        paths: Vec<PathBuf>,
        start_index: usize,
        autoplay: bool,
    },
    PlayPath(PathBuf),
    PlayPathStreaming {
        path: PathBuf,
        stream: StreamWait,
    },
    PlayPathRange {
        path: PathBuf,
        start_ms: u64,
        duration_ms: Option<u64>,
    },
    Enqueue(Vec<PathBuf>),
    Pause,
    Resume,
    TogglePlayPause,
    Stop,
    SeekMs(u64),
    SetVolume(f32),
    Next,
    Previous,
    SetRepeat(RepeatMode),
    SetShuffle(bool),
    SetCrossfadeMs(u32),
    ClearQueue,
    Shutdown,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayerEvent {
    StateChanged(PlaybackState),
    TrackChanged {
        path: PathBuf,
        index: usize,
        duration_ms: u64,
    },
    QueueChanged {
        len: usize,
    },
    TrackEnded {
        path: PathBuf,
    },
    Error {
        message: String,
        path: Option<PathBuf>,
    },
    VolumeChanged(f32),
    RepeatChanged(RepeatMode),
    ShuffleChanged(bool),
    Seeked {
        position_ms: u64,
    },
}

/// Handle to the background playback actor thread.
pub struct PlaybackEngine {
    command_tx: Sender<PlayerCommand>,
    snapshot: Arc<RwLock<PlayerSnapshot>>,
    events: Arc<Mutex<Receiver<PlayerEvent>>>,
    join: Option<JoinHandle<()>>,
}

impl PlaybackEngine {
    pub fn new() -> Result<Self> {
        let snapshot = Arc::new(RwLock::new(PlayerSnapshot::initial(DEFAULT_VOLUME)));
        let thread_snapshot = snapshot.clone();
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let join = std::thread::Builder::new()
            .name("x-music-player".into())
            .spawn(move || {
                let manager = PlaybackManager::new(event_tx, thread_snapshot);
                manager.run(command_rx);
            })
            .map_err(|err| {
                EngineError::Audio(format!("failed to start playback thread: {err}"))
            })?;
        Ok(Self {
            command_tx,
            snapshot,
            events: Arc::new(Mutex::new(event_rx)),
            join: Some(join),
        })
    }

    pub fn send(&self, command: PlayerCommand) {
        let _ = self.command_tx.send(command);
    }

    pub fn play_path(&self, path: impl Into<PathBuf>) {
        self.send(PlayerCommand::PlayPath(path.into()));
    }

    pub fn play_path_streaming(&self, path: impl Into<PathBuf>, stream: StreamWait) {
        self.send(PlayerCommand::PlayPathStreaming {
            path: path.into(),
            stream,
        });
    }

    pub fn play_path_range(
        &self,
        path: impl Into<PathBuf>,
        start_ms: u64,
        duration_ms: Option<u64>,
    ) {
        self.send(PlayerCommand::PlayPathRange {
            path: path.into(),
            start_ms,
            duration_ms,
        });
    }

    pub fn play_queue(&self, paths: Vec<PathBuf>, start_index: usize, autoplay: bool) {
        self.send(PlayerCommand::SetQueue {
            paths,
            start_index,
            autoplay,
        });
    }

    pub fn enqueue(&self, paths: Vec<PathBuf>) {
        self.send(PlayerCommand::Enqueue(paths));
    }

    pub fn pause(&self) {
        self.send(PlayerCommand::Pause);
    }

    pub fn resume(&self) {
        self.send(PlayerCommand::Resume);
    }

    pub fn toggle_play_pause(&self) {
        self.send(PlayerCommand::TogglePlayPause);
    }

    pub fn stop(&self) {
        self.send(PlayerCommand::Stop);
    }

    pub fn seek_ms(&self, position_ms: u64) {
        self.send(PlayerCommand::SeekMs(position_ms));
    }

    pub fn set_volume(&self, volume: f32) {
        self.send(PlayerCommand::SetVolume(volume));
    }

    pub fn next(&self) {
        self.send(PlayerCommand::Next);
    }

    pub fn previous(&self) {
        self.send(PlayerCommand::Previous);
    }

    pub fn set_repeat(&self, mode: RepeatMode) {
        self.send(PlayerCommand::SetRepeat(mode));
    }

    pub fn set_shuffle(&self, enabled: bool) {
        self.send(PlayerCommand::SetShuffle(enabled));
    }

    pub fn set_crossfade_ms(&self, milliseconds: u32) {
        self.send(PlayerCommand::SetCrossfadeMs(milliseconds));
    }

    pub fn clear_queue(&self) {
        self.send(PlayerCommand::ClearQueue);
    }

    pub fn snapshot(&self) -> PlayerSnapshot {
        match self.snapshot.read() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    pub fn try_recv_event(&self) -> Option<PlayerEvent> {
        match self.events.lock() {
            Ok(events) => events.try_recv().ok(),
            Err(poisoned) => poisoned.into_inner().try_recv().ok(),
        }
    }

    pub fn drain_events(&self) -> Vec<PlayerEvent> {
        let mut events = Vec::new();
        while let Some(event) = self.try_recv_event() {
            events.push(event);
        }
        events
    }

    pub fn shutdown(&mut self) {
        if self.join.is_none() {
            return;
        }
        self.send(PlayerCommand::Shutdown);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for PlaybackEngine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct WorkerHandle {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

struct PlaybackManager {
    events: Sender<PlayerEvent>,
    snapshot: Arc<RwLock<PlayerSnapshot>>,
    shared: Arc<SharedOutput>,
    queue: QueueState,
    state: PlaybackState,
    volume: f32,
    crossfade_ms: u32,
    output: Option<OutputDevice>,
    worker: Option<WorkerHandle>,
    stream: Option<StreamWait>,
    pending_stream: Option<StreamWait>,
    clip_start_ms: u64,
    current_duration_ms: u64,
    base_ms: u64,
}

impl PlaybackManager {
    fn new(events: Sender<PlayerEvent>, snapshot: Arc<RwLock<PlayerSnapshot>>) -> Self {
        Self {
            events,
            snapshot,
            shared: Arc::new(SharedOutput::new(DEFAULT_VOLUME)),
            queue: QueueState::new(),
            state: PlaybackState::Stopped,
            volume: DEFAULT_VOLUME,
            crossfade_ms: 0,
            output: None,
            worker: None,
            stream: None,
            pending_stream: None,
            clip_start_ms: 0,
            current_duration_ms: 0,
            base_ms: 0,
        }
    }

    fn run(mut self, commands: Receiver<PlayerCommand>) {
        loop {
            match commands.recv_timeout(TICK_INTERVAL) {
                Ok(PlayerCommand::Shutdown) => break,
                Ok(command) => self.handle_command(command),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            self.tick();
        }
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.halt_transport();
        self.shared.active.store(false, Ordering::Release);
        self.state = PlaybackState::Stopped;
        self.output = None;
        self.publish();
    }

    fn handle_command(&mut self, command: PlayerCommand) {
        match command {
            PlayerCommand::SetQueue {
                paths,
                start_index,
                autoplay,
            } => self.set_queue(paths, start_index, autoplay),
            PlayerCommand::PlayPath(path) => {
                self.pending_stream = None;
                self.play_path(path);
            }
            PlayerCommand::PlayPathStreaming { path, stream } => {
                self.pending_stream = Some(stream);
                self.play_path(path);
            }
            PlayerCommand::PlayPathRange {
                path,
                start_ms,
                duration_ms,
            } => self.play_path_range(path, start_ms, duration_ms),
            PlayerCommand::Enqueue(paths) => self.enqueue(paths),
            PlayerCommand::Pause => self.pause(),
            PlayerCommand::Resume => self.resume(),
            PlayerCommand::TogglePlayPause => self.toggle_play_pause(),
            PlayerCommand::Stop => self.stop(),
            PlayerCommand::SeekMs(position_ms) => self.seek(position_ms),
            PlayerCommand::SetVolume(volume) => self.set_volume(volume),
            PlayerCommand::Next => self.next(),
            PlayerCommand::Previous => self.previous(),
            PlayerCommand::SetRepeat(mode) => {
                self.queue.set_repeat(mode);
                self.emit(PlayerEvent::RepeatChanged(mode));
                self.publish();
            }
            PlayerCommand::SetShuffle(enabled) => {
                self.queue.set_shuffle(enabled);
                self.emit(PlayerEvent::ShuffleChanged(enabled));
                self.publish();
            }
            PlayerCommand::SetCrossfadeMs(milliseconds) => {
                self.set_crossfade_ms(milliseconds);
            }
            PlayerCommand::ClearQueue => self.clear_queue(),
            PlayerCommand::Shutdown => {}
        }
    }
}

impl PlaybackManager {
    fn set_queue(&mut self, paths: Vec<PathBuf>, start_index: usize, autoplay: bool) {
        let previous = self.state;
        self.pending_stream = None;
        self.halt_transport();
        self.queue.set_items(paths, start_index);
        self.current_duration_ms = 0;
        self.clip_start_ms = 0;
        self.base_ms = 0;
        if let Some(path) = self.queue.current_path().cloned()
            && let Ok(info) = probe_audio_info(&path)
        {
            self.current_duration_ms = info.duration_ms;
        }
        self.emit(PlayerEvent::QueueChanged {
            len: self.queue.items().len(),
        });
        if !autoplay || self.queue.items().is_empty() {
            self.state = PlaybackState::Stopped;
            if previous != PlaybackState::Stopped {
                self.emit(PlayerEvent::StateChanged(self.state));
            }
            self.publish();
            return;
        }
        if let Some(index) = self.queue.current_index() {
            self.play_index(index, 0);
        }
    }

    fn play_path(&mut self, path: PathBuf) {
        self.halt_transport();
        self.queue.set_items(vec![path], 0);
        self.clip_start_ms = 0;
        self.current_duration_ms = 0;
        self.emit(PlayerEvent::QueueChanged { len: 1 });
        self.play_index(0, 0);
    }

    fn play_path_range(&mut self, path: PathBuf, start_ms: u64, duration_ms: Option<u64>) {
        self.pending_stream = None;
        self.halt_transport();
        self.queue.set_items(vec![path], 0);
        self.current_duration_ms = 0;
        self.emit(PlayerEvent::QueueChanged { len: 1 });
        self.play_index_range(0, start_ms, start_ms, duration_ms);
    }

    fn enqueue(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        self.queue.enqueue(paths);
        self.emit(PlayerEvent::QueueChanged {
            len: self.queue.items().len(),
        });
        self.publish();
    }

    fn clear_queue(&mut self) {
        let previous = self.state;
        self.pending_stream = None;
        self.stream = None;
        self.halt_transport();
        self.queue.clear();
        self.clip_start_ms = 0;
        self.current_duration_ms = 0;
        self.state = PlaybackState::Stopped;
        self.emit(PlayerEvent::QueueChanged { len: 0 });
        if previous != PlaybackState::Stopped {
            self.emit(PlayerEvent::StateChanged(self.state));
        }
        self.publish();
    }

    fn pause(&mut self) {
        if self.state != PlaybackState::Playing {
            return;
        }
        self.shared.begin_fade_out();
        self.wait_for_output_silence();
        self.state = PlaybackState::Paused;
        self.shared.paused.store(true, Ordering::Release);
        self.emit(PlayerEvent::StateChanged(self.state));
        self.publish();
    }

    fn resume(&mut self) {
        match self.state {
            PlaybackState::Playing => {}
            PlaybackState::Paused => {
                self.shared.set_gain_target(self.volume);
                self.shared.paused.store(false, Ordering::Release);
                self.state = PlaybackState::Playing;
                self.emit(PlayerEvent::StateChanged(self.state));
                self.publish();
            }
            PlaybackState::Stopped => {
                let index = self.queue.current_index().or_else(|| {
                    (!self.queue.items().is_empty()).then_some(0)
                });
                if let Some(index) = index {
                    let relative = self
                        .base_ms
                        .saturating_sub(self.clip_start_ms)
                        .min(self.current_duration_ms);
                    let duration =
                        (self.current_duration_ms > 0).then_some(self.current_duration_ms);
                    self.play_index_range(
                        index,
                        self.clip_start_ms.saturating_add(relative),
                        self.clip_start_ms,
                        duration,
                    );
                }
            }
        }
    }

    fn toggle_play_pause(&mut self) {
        match self.state {
            PlaybackState::Playing => self.pause(),
            PlaybackState::Paused | PlaybackState::Stopped => self.resume(),
        }
    }

    fn stop(&mut self) {
        let previous = self.state;
        self.pending_stream = None;
        self.stream = None;
        self.halt_transport();
        self.state = PlaybackState::Stopped;
        if previous != PlaybackState::Stopped {
            self.emit(PlayerEvent::StateChanged(self.state));
        }
        self.publish();
    }

    fn next(&mut self) {
        if self.queue.items().is_empty() {
            return;
        }
        if let Some(index) = self.queue.advance(false) {
            self.play_index(index, 0);
        } else if self.state != PlaybackState::Stopped {
            let previous = self.state;
            self.halt_transport();
            self.state = PlaybackState::Stopped;
            if previous != PlaybackState::Stopped {
                self.emit(PlayerEvent::StateChanged(self.state));
            }
            self.publish();
        }
    }

    fn previous(&mut self) {
        if self.queue.items().is_empty() {
            return;
        }
        if matches!(self.state, PlaybackState::Playing | PlaybackState::Paused)
            && self.position_ms() > 3_000
        {
            self.seek(0);
            return;
        }
        let current = self.queue.current_index();
        if let Some(index) = self.queue.previous() {
            self.play_index(index, 0);
            return;
        }
        if let Some(index) = current {
            if self.state == PlaybackState::Stopped {
                self.play_index(index, 0);
            } else {
                self.seek(0);
            }
        } else if self.state == PlaybackState::Stopped && !self.queue.items().is_empty() {
            self.play_index(0, 0);
        }
    }

    fn seek(&mut self, requested_ms: u64) {
        let max = self.current_duration_ms;
        let relative = if max > 0 {
            requested_ms.min(max)
        } else {
            requested_ms
        };
        let target = self.clip_start_ms.saturating_add(relative);
        match self.state {
            PlaybackState::Stopped => {
                self.base_ms = target;
                self.emit(PlayerEvent::Seeked {
                    position_ms: relative,
                });
                self.publish();
            }
            PlaybackState::Playing | PlaybackState::Paused => {
                let Some(path) = self.queue.current_path().cloned() else {
                    return;
                };
                let state = self.state;
                self.halt_transport();
                self.base_ms = target;
                if let Err(err) = self.ensure_output() {
                    self.state = PlaybackState::Stopped;
                    self.emit_error(err.to_string());
                    self.emit(PlayerEvent::StateChanged(self.state));
                    self.publish();
                    return;
                }
                self.configure_fade(relative, self.current_duration_ms);
                if let Err(err) = self.spawn_worker(
                    &path,
                    target,
                    Some(self.current_duration_ms.saturating_sub(relative)),
                ) {
                    self.state = PlaybackState::Stopped;
                    self.emit_error(err.to_string());
                    self.emit(PlayerEvent::StateChanged(self.state));
                    self.publish();
                    return;
                }
                if state == PlaybackState::Playing {
                    self.shared.set_gain_target(self.volume);
                } else {
                    self.shared.set_gain_target(0.0);
                }
                self.shared.paused.store(state == PlaybackState::Paused, Ordering::Release);
                self.shared.active.store(true, Ordering::Release);
                self.state = state;
                self.emit(PlayerEvent::Seeked {
                    position_ms: relative,
                });
                self.publish();
            }
        }
    }

    fn set_volume(&mut self, volume: f32) {
        let clamped = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.volume = clamped;
        if self.state == PlaybackState::Playing {
            self.shared.set_gain_target(clamped);
        } else {
            self.shared.set_gain_target(0.0);
        }
        self.emit(PlayerEvent::VolumeChanged(clamped));
        self.publish();
    }

    fn set_crossfade_ms(&mut self, milliseconds: u32) {
        self.crossfade_ms = milliseconds.min(10_000);
        self.configure_fade(
            self.base_ms.saturating_sub(self.clip_start_ms),
            self.current_duration_ms,
        );
    }

    fn configure_fade(&self, base_ms: u64, duration_ms: u64) {
        let Some(device) = self.output.as_ref() else {
            return;
        };
        let rate = u64::from(device.info.sample_rate).max(1);
        let base_frames = base_ms.saturating_mul(rate) / 1000;
        let duration_frames = duration_ms.saturating_mul(rate) / 1000;
        let fade_frames = u64::from(self.crossfade_ms).saturating_mul(rate) / 1000;
        self.shared
            .configure_timing(base_frames, duration_frames, fade_frames);
    }

    fn play_index(&mut self, index: usize, start_ms: u64) {
        self.play_index_range(index, start_ms, 0, None);
    }

    fn play_index_range(
        &mut self,
        index: usize,
        start_ms: u64,
        clip_start_ms: u64,
        play_duration_ms: Option<u64>,
    ) {
        if index >= self.queue.items().len() {
            return;
        }
        let previous_state = self.state;
        let stream = self.pending_stream.take();
        self.halt_transport();
        self.stream = stream;
        self.queue.jump_to(index);
        let Some(path) = self.queue.current_path().cloned() else {
            return;
        };
        self.current_duration_ms = 0;
        let info = match probe_audio_info(&path) {
            Ok(info) => info,
            Err(err) => {
                self.state = PlaybackState::Stopped;
                self.emit_error(err.to_string());
                if previous_state != PlaybackState::Stopped {
                    self.emit(PlayerEvent::StateChanged(self.state));
                }
                self.publish();
                return;
            }
        };
        if let Err(err) = self.ensure_output() {
            self.state = PlaybackState::Stopped;
            self.emit_error(err.to_string());
            if previous_state != PlaybackState::Stopped {
                self.emit(PlayerEvent::StateChanged(self.state));
            }
            self.publish();
            return;
        }
        let clip_start = clip_start_ms.min(info.duration_ms);
        let track_duration = play_duration_ms
            .map(|duration| duration.min(info.duration_ms.saturating_sub(clip_start)))
            .unwrap_or_else(|| info.duration_ms.saturating_sub(clip_start));
        let target = start_ms.min(clip_start.saturating_add(track_duration));
        self.clip_start_ms = clip_start;
        self.current_duration_ms = track_duration;
        self.base_ms = target;
        let relative = target.saturating_sub(clip_start);
        self.configure_fade(relative, track_duration);
        self.shared.paused.store(false, Ordering::Release);
        self.state = PlaybackState::Playing;
        if let Err(err) = self.spawn_worker(
            &path,
            target,
            Some(track_duration.saturating_sub(relative)),
        ) {
            self.state = PlaybackState::Stopped;
            self.shared.active.store(false, Ordering::Release);
            self.emit_error(err.to_string());
            if previous_state != PlaybackState::Stopped {
                self.emit(PlayerEvent::StateChanged(self.state));
            }
            self.publish();
            return;
        }
        self.shared.set_gain_target(self.volume);
        self.shared.active.store(true, Ordering::Release);
        self.emit(PlayerEvent::TrackChanged {
            path,
            index,
            duration_ms: track_duration,
        });
        if previous_state != PlaybackState::Playing {
            self.emit(PlayerEvent::StateChanged(PlaybackState::Playing));
        }
        self.publish();
    }

    fn tick(&mut self) {
        if let Some(message) = self.shared.take_error() {
            if self.state != PlaybackState::Stopped || self.worker.is_some() {
                let previous = self.state;
                self.emit_error(message);
                // A stream error usually means the device disappeared or the
                // endpoint changed. Do not keep the dead cpal stream cached.
                self.output = None;
                self.pending_stream = None;
                self.stream = None;
                self.halt_transport();
                self.state = PlaybackState::Stopped;
                if previous != PlaybackState::Stopped {
                    self.emit(PlayerEvent::StateChanged(self.state));
                }
                self.publish();
            }
            return;
        }
        if self.state == PlaybackState::Playing
            && self.shared.finished.swap(false, Ordering::AcqRel)
        {
            let previous = self.state;
            let ended_path = self.queue.current_path().cloned();
            self.halt_transport();
            if let Some(path) = ended_path {
                self.emit(PlayerEvent::TrackEnded { path });
            }
            match self.queue.advance(true) {
                Some(index) => self.play_index(index, 0),
                None => {
                    self.state = PlaybackState::Stopped;
                    if previous != PlaybackState::Stopped {
                        self.emit(PlayerEvent::StateChanged(self.state));
                    }
                    self.publish();
                }
            }
            return;
        }
        self.publish();
    }

    fn ensure_output(&mut self) -> Result<()> {
        if self.output.is_some() {
            return Ok(());
        }
        let device = build_output_stream(self.shared.clone())?;
        self.output = Some(device);
        self.configure_fade(
            self.base_ms.saturating_sub(self.clip_start_ms),
            self.current_duration_ms,
        );
        Ok(())
    }

    fn spawn_worker(
        &mut self,
        path: &Path,
        start_ms: u64,
        play_duration_ms: Option<u64>,
    ) -> Result<()> {
        let info: OutputInfo = self
            .output
            .as_ref()
            .map(|device| device.info)
            .ok_or_else(|| EngineError::Audio("audio output is not initialized".into()))?;
        let stop = Arc::new(AtomicBool::new(false));
        let max_frames = (info.sample_rate as usize).saturating_mul(2).max(1);
        let join = decoder::spawn_decoder(
            path.to_path_buf(),
            start_ms,
            play_duration_ms,
            info.sample_rate,
            info.channels,
            max_frames,
            self.shared.clone(),
            stop.clone(),
            self.stream.clone(),
        )
        .map_err(|err| EngineError::Audio(format!("failed to start decoder thread: {err}")))?;
        self.worker = Some(WorkerHandle {
            stop,
            join: Some(join),
        });
        Ok(())
    }

    fn stop_worker(&mut self) {
        if let Some(mut worker) = self.worker.take() {
            worker.stop.store(true, Ordering::Release);
            if let Some(join) = worker.join.take() {
                let _ = join.join();
            }
        }
    }

    fn halt_transport(&mut self) {
        self.fade_out_transport();
        self.stop_worker();
        self.shared.active.store(false, Ordering::Release);
        self.shared.generation.fetch_add(1, Ordering::AcqRel);
        self.shared.reset_transport();
        self.base_ms = 0;
    }

    fn fade_out_transport(&mut self) {
        self.shared.begin_fade_out();
        if self.output.is_none() || !self.shared.active.load(Ordering::Acquire) {
            return;
        }
        self.wait_for_output_silence();
    }

    fn wait_for_output_silence(&self) {
        if self.output.is_none() {
            return;
        }
        let deadline = Instant::now() + Duration::from_millis(OUTPUT_FADE_TIMEOUT_MS);
        while self.shared.gain() > 0.001 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn position_ms(&self) -> u64 {
        let Some(device) = self.output.as_ref() else {
            return self.base_ms;
        };
        let rate = u64::from(device.info.sample_rate).max(1);
        let frames = self.shared.played_frames.load(Ordering::Relaxed);
        let elapsed = frames.saturating_mul(1000) / rate;
        let position = self
            .base_ms
            .saturating_add(elapsed)
            .saturating_sub(self.clip_start_ms);
        if self.current_duration_ms > 0 {
            position.min(self.current_duration_ms)
        } else {
            position
        }
    }

    fn emit(&self, event: PlayerEvent) {
        let _ = self.events.send(event);
    }

    fn emit_error(&mut self, message: String) {
        let path = self.queue.current_path().cloned();
        self.emit(PlayerEvent::Error { message, path });
    }

    fn publish(&mut self) {
        let snapshot = PlayerSnapshot {
            state: self.state,
            current_path: self.queue.current_path().cloned(),
            range_start_ms: self.clip_start_ms,
            queue: self.queue.items().to_vec(),
            current_index: self.queue.current_index(),
            position_ms: self.position_ms(),
            duration_ms: self.current_duration_ms,
            volume: self.volume,
            repeat: self.queue.repeat(),
            shuffle: self.queue.shuffle(),
        };
        if let Ok(mut guard) = self.snapshot.write() {
            if *guard != snapshot {
                *guard = snapshot;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drain_until_idle(engine: &PlaybackEngine, limit: usize) -> Vec<PlayerEvent> {
        let mut events = Vec::new();
        for _ in 0..limit {
            std::thread::sleep(Duration::from_millis(10));
            events.extend(engine.drain_events());
            if !events.is_empty() {
                // Give the actor one more tick to publish its snapshot.
                std::thread::sleep(Duration::from_millis(15));
                events.extend(engine.drain_events());
                break;
            }
        }
        events
    }

    #[test]
    fn controls_queue_volume_repeat_and_shuffle_without_audio_device() {
        let mut engine = PlaybackEngine::new().unwrap();
        engine.set_volume(0.3);
        std::thread::sleep(Duration::from_millis(40));
        let snapshot = engine.snapshot();
        assert!((snapshot.volume - 0.3).abs() < 1e-6);
        assert_eq!(snapshot.state, PlaybackState::Stopped);
        assert!(snapshot.queue.is_empty());

        let a = PathBuf::from("a.flac");
        let b = PathBuf::from("b.flac");
        engine.play_queue(vec![a.clone(), b.clone()], 1, false);
        std::thread::sleep(Duration::from_millis(40));
        let snapshot = engine.snapshot();
        assert_eq!(snapshot.queue, vec![a, b]);
        assert_eq!(snapshot.current_index, Some(1));
        assert_eq!(snapshot.state, PlaybackState::Stopped);

        engine.set_repeat(RepeatMode::All);
        engine.set_shuffle(true);
        std::thread::sleep(Duration::from_millis(40));
        let snapshot = engine.snapshot();
        assert_eq!(snapshot.repeat, RepeatMode::All);
        assert!(snapshot.shuffle);
        assert_eq!(snapshot.queue.len(), 2);

        let events = engine.drain_events();
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::VolumeChanged(v) if (*v - 0.3).abs() < 1e-6)));
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::QueueChanged { len: 2 })));
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::RepeatChanged(RepeatMode::All))));
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::ShuffleChanged(true))));

        engine.clear_queue();
        std::thread::sleep(Duration::from_millis(40));
        let snapshot = engine.snapshot();
        assert!(snapshot.queue.is_empty());
        assert_eq!(snapshot.current_path, None);
        engine.shutdown();
    }

    #[test]
    fn missing_file_reports_error_and_stays_stopped() {
        let mut engine = PlaybackEngine::new().unwrap();
        let missing = std::env::temp_dir().join("x-music-engine-definitely-missing-6817.flac");
        engine.play_path(missing.clone());
        let events = drain_until_idle(&engine, 200);
        assert!(events.iter().any(|event| matches!(event, PlayerEvent::Error { .. })), "events={events:?}");
        let snapshot = engine.snapshot();
        assert_eq!(snapshot.state, PlaybackState::Stopped);
        assert_eq!(snapshot.current_path.as_deref(), Some(missing.as_path()));
        engine.shutdown();
    }

    #[test]
    fn pause_and_stop_fade_gain_out_before_silencing() {
        let snapshot = Arc::new(RwLock::new(PlayerSnapshot::initial(DEFAULT_VOLUME)));
        let (events, _receiver) = mpsc::channel();
        let mut manager = PlaybackManager::new(events, snapshot);

        manager.shared.set_gain_target(0.6);
        manager.state = PlaybackState::Playing;
        manager.pause();
        assert_eq!(manager.state, PlaybackState::Paused);
        assert!(manager.shared.paused.load(Ordering::Acquire));
        assert_eq!(manager.shared.gain_target(), 0.0);

        manager.resume();
        assert_eq!(manager.state, PlaybackState::Playing);
        assert!(!manager.shared.paused.load(Ordering::Acquire));
        assert!((manager.shared.gain_target() - manager.volume).abs() < 1e-6);

        manager.state = PlaybackState::Playing;
        manager.shared.set_gain_target(0.6);
        manager.stop();
        assert_eq!(manager.state, PlaybackState::Stopped);
        assert_eq!(manager.shared.gain_target(), 0.0);
        assert_eq!(manager.shared.gain(), 0.0);
    }

    fn write_short_wav(path: &Path, seconds: f32, sample_rate: u32, channels: u16) {
        let frames = (seconds * sample_rate as f32) as u32;
        let data_len = frames * u32::from(channels) * 2;
        let mut bytes = Vec::with_capacity(44 + data_len as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * u32::from(channels) * 2).to_le_bytes());
        bytes.extend_from_slice(&(channels * 2).to_le_bytes());
        bytes.extend_from_slice(&16_u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for frame in 0..frames {
            let value = if (frame / 16) % 2 == 0 { 0.25_f32 } else { -0.25 };
            let sample = (value * i16::MAX as f32) as i16;
            for _ in 0..channels {
                bytes.extend_from_slice(&sample.to_le_bytes());
            }
        }
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn plays_generated_wav_through_output_stream_to_completion() {
        let dir = std::env::temp_dir().join(format!(
            "x-music-engine-playback-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("short.wav");
        write_short_wav(&path, 0.25, 8_000, 1);

        let mut engine = PlaybackEngine::new().unwrap();
        engine.play_path(path.clone());
        let deadline = std::time::Instant::now() + Duration::from_secs(6);
        let mut saw_track = false;
        let mut saw_position = false;
        let mut completed = false;
        let mut device_unavailable: Option<String> = None;
        while std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(15));
            for event in engine.drain_events() {
                match event {
                    PlayerEvent::TrackChanged { .. } => saw_track = true,
                    PlayerEvent::TrackEnded { .. } => completed = true,
                    PlayerEvent::StateChanged(PlaybackState::Stopped) if saw_track => {
                        completed = true;
                    }
                    PlayerEvent::Error { message, .. } => {
                        if message.contains("audio output") {
                            device_unavailable = Some(message);
                        } else {
                            panic!("unexpected playback error: {message}");
                        }
                    }
                    _ => {}
                }
            }
            let snapshot = engine.snapshot();
            if snapshot.position_ms > 0 {
                saw_position = true;
            }
            if device_unavailable.is_some() || completed {
                break;
            }
        }
        engine.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
        if let Some(message) = device_unavailable {
            eprintln!("skipping end-to-end playback assertion: {message}");
            return;
        }
        assert!(saw_track, "playback never started");
        assert!(saw_position, "playback position never advanced");
        assert!(completed, "playback never completed");
    }

    #[test]
    fn plays_clipped_range_with_cue_relative_timing() {
        let dir = std::env::temp_dir().join(format!(
            "x-music-engine-range-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("range.wav");
        write_short_wav(&path, 0.6, 8_000, 1);

        let mut engine = PlaybackEngine::new().unwrap();
        engine.set_volume(0.0);
        engine.play_path_range(path.clone(), 200, Some(150));
        let deadline = std::time::Instant::now() + Duration::from_secs(6);
        let mut saw_range_track = false;
        let mut saw_position = false;
        let mut completed = false;
        let mut device_unavailable = false;
        while std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(15));
            for event in engine.drain_events() {
                match event {
                    PlayerEvent::TrackChanged { duration_ms, .. } => {
                        assert_eq!(duration_ms, 150);
                        saw_range_track = true;
                    }
                    PlayerEvent::TrackEnded { .. } => completed = true,
                    PlayerEvent::Error { message, .. } if message.contains("audio output") => {
                        device_unavailable = true;
                    }
                    PlayerEvent::Error { message, .. } => {
                        panic!("unexpected playback error: {message}");
                    }
                    _ => {}
                }
            }
            let snapshot = engine.snapshot();
            if saw_range_track {
                assert_eq!(snapshot.range_start_ms, 200);
            }
            if snapshot.position_ms > 0 {
                assert!(snapshot.position_ms <= 150);
                saw_position = true;
            }
            if device_unavailable || completed {
                break;
            }
        }
        engine.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
        if device_unavailable {
            eprintln!("skipping range playback assertion: audio output unavailable");
            return;
        }
        assert!(saw_range_track, "range playback never started");
        assert!(saw_position, "range playback position never advanced");
        assert!(completed, "range playback never completed");
    }
}
