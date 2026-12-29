use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Duration;

const ACTIVE: u8 = 0;
const COMPLETE: u8 = 1;
const FAILED: u8 = 2;

/// Shared lifecycle flag for a progressive online audio download.
#[derive(Clone, Debug)]
pub struct StreamWait {
    state: Arc<AtomicU8>,
}

impl Default for StreamWait {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for StreamWait {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.state, &other.state)
    }
}

impl StreamWait {
    pub fn new() -> Self {
        Self {
            state: Arc::new(AtomicU8::new(ACTIVE)),
        }
    }

    pub fn complete(&self) {
        self.state.store(COMPLETE, Ordering::Release);
    }

    pub fn fail(&self) {
        self.state.store(FAILED, Ordering::Release);
    }

    pub fn is_complete(&self) -> bool {
        self.state.load(Ordering::Acquire) == COMPLETE
    }

    pub fn is_failed(&self) -> bool {
        self.state.load(Ordering::Acquire) == FAILED
    }

    /// Block until the download finishes, fails, or playback is cancelled.
    pub(crate) fn wait_until_finished(&self, stop: &AtomicBool) -> bool {
        loop {
            if stop.load(Ordering::Relaxed) {
                return false;
            }
            match self.state.load(Ordering::Acquire) {
                COMPLETE => return true,
                FAILED => return false,
                _ => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    }
}

/// Sidecar marker present while `dest` is still being downloaded.
pub fn streaming_marker_path(dest: &Path) -> PathBuf {
    let mut name = dest.as_os_str().to_os_string();
    name.push(".downloading");
    PathBuf::from(name)
}
