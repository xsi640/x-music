use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{EngineError, Result};

/// How playback proceeds when the end of the queue is reached.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::All => "all",
            Self::One => "one",
        }
    }

    pub fn from_str(value: &str) -> Result<Self> {
        match value {
            "off" => Ok(Self::Off),
            "all" => Ok(Self::All),
            "one" => Ok(Self::One),
            other => Err(EngineError::Library(format!(
                "unknown repeat mode: {other}"
            ))),
        }
    }
}

/// Queue, shuffle order and current cursor. Pure state, no audio I/O.
#[derive(Clone, Debug, Default)]
pub struct QueueState {
    items: Vec<PathBuf>,
    order: Vec<usize>,
    cursor: Option<usize>,
    current: Option<usize>,
    repeat: RepeatMode,
    shuffle: bool,
    seed: u64,
}

impl QueueState {
    pub fn new() -> Self {
        Self {
            seed: 0x9E37_79B9_7F4A_7C15,
            ..Self::default()
        }
    }

    pub fn items(&self) -> &[PathBuf] {
        &self.items
    }

    pub fn current_index(&self) -> Option<usize> {
        self.current
    }

    pub fn current_path(&self) -> Option<&PathBuf> {
        self.current.and_then(|index| self.items.get(index))
    }

    pub fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    pub fn set_items(&mut self, items: Vec<PathBuf>, start_index: usize) {
        self.items = items;
        self.current = if self.items.is_empty() {
            None
        } else {
            Some(start_index.min(self.items.len() - 1))
        };
        self.rebuild_order();
    }

    pub fn enqueue(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        self.items.extend(paths);
        self.rebuild_order();
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.order.clear();
        self.cursor = None;
        self.current = None;
    }

    pub fn jump_to(&mut self, index: usize) -> bool {
        if index >= self.items.len() {
            return false;
        }
        self.current = Some(index);
        self.cursor = self
            .order
            .iter()
            .position(|item| *item == index)
            .or_else(|| (!self.order.is_empty()).then_some(0));
        true
    }

    pub fn set_repeat(&mut self, mode: RepeatMode) {
        self.repeat = mode;
    }

    pub fn set_shuffle(&mut self, enabled: bool) {
        if self.shuffle == enabled {
            return;
        }
        self.shuffle = enabled;
        self.rebuild_order();
    }

    /// Advance to the next track. `automatic` distinguishes natural track
    /// completion from an explicit Next press.
    pub fn advance(&mut self, automatic: bool) -> Option<usize> {
        if self.items.is_empty() {
            return None;
        }
        if automatic && self.repeat == RepeatMode::One {
            if let Some(current) = self.current {
                return Some(current);
            }
        }
        let next_cursor = match self.cursor {
            Some(cursor) if cursor + 1 < self.order.len() => cursor + 1,
            Some(_) if self.repeat == RepeatMode::All => 0,
            None if !self.order.is_empty() => 0,
            _ => return None,
        };
        self.cursor = Some(next_cursor);
        self.current = Some(self.order[next_cursor]);
        self.current
    }

    /// Move to the previous track. Returns `None` when already at the start
    /// (the caller decides whether to restart the current track).
    pub fn previous(&mut self) -> Option<usize> {
        if self.items.is_empty() {
            return None;
        }
        let Some(cursor) = self.cursor else {
            return None;
        };
        let prev_cursor = if cursor > 0 {
            cursor - 1
        } else if self.repeat == RepeatMode::All {
            self.order.len() - 1
        } else {
            return None;
        };
        self.cursor = Some(prev_cursor);
        self.current = Some(self.order[prev_cursor]);
        self.current
    }

    fn rebuild_order(&mut self) {
        let len = self.items.len();
        self.order = (0..len).collect();
        if len == 0 {
            self.cursor = None;
            return;
        }
        if self.shuffle {
            for i in (1..len).rev() {
                let j = self.next_random() as usize % (i + 1);
                self.order.swap(i, j);
            }
            if let Some(current) = self.current {
                if let Some(pos) = self.order.iter().position(|index| *index == current) {
                    self.order.swap(0, pos);
                }
            }
        }
        let cursor = if let Some(current) = self.current {
            self.order
                .iter()
                .position(|index| *index == current)
                .unwrap_or(0)
        } else {
            0
        };
        self.cursor = Some(cursor);
        if self.current.is_none() {
            self.current = self.order.first().copied();
        }
    }

    fn next_random(&mut self) -> u64 {
        // xorshift64*: deterministic and dependency-free, adequate for shuffle.
        let mut x = self.seed;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.seed = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(len: usize) -> QueueState {
        let mut state = QueueState::new();
        let paths = (0..len).map(|i| PathBuf::from(format!("track-{i}.flac"))).collect();
        state.set_items(paths, 0);
        state
    }

    #[test]
    fn advances_and_stops_at_end() {
        let mut state = queue(3);
        assert_eq!(state.advance(false), Some(1));
        assert_eq!(state.advance(false), Some(2));
        assert_eq!(state.advance(false), None);
        assert_eq!(state.current_index(), Some(2));
    }

    #[test]
    fn repeat_all_wraps_without_changing_order() {
        let mut state = queue(3);
        state.set_repeat(RepeatMode::All);
        state.jump_to(2);
        assert_eq!(state.advance(false), Some(0));
        assert_eq!(state.current_path().unwrap(), &PathBuf::from("track-0.flac"));
    }

    #[test]
    fn repeat_one_only_repeats_on_auto_advance() {
        let mut state = queue(3);
        state.set_repeat(RepeatMode::One);
        state.jump_to(1);
        assert_eq!(state.advance(true), Some(1));
        assert_eq!(state.advance(false), Some(2));
        assert_eq!(state.advance(false), None);
    }

    #[test]
    fn previous_restarts_semantics() {
        let mut state = queue(3);
        state.jump_to(1);
        assert_eq!(state.previous(), Some(0));
        assert_eq!(state.previous(), None);
    }

    #[test]
    fn shuffle_keeps_current_track_and_permutation() {
        let mut state = queue(8);
        state.jump_to(3);
        state.set_shuffle(true);
        assert_eq!(state.current_index(), Some(3));
        let mut seen = vec![3usize];
        while let Some(index) = state.advance(false) {
            seen.push(index);
        }
        seen.sort_unstable();
        assert_eq!(seen, (0..8).collect::<Vec<_>>());
    }
}
