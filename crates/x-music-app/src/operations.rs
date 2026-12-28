use x_music_core::TrackId;

pub const OPERATION_VISIBLE_DELAY_MS: u32 = 150;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationKind {
    Scan,
    OnlineSearch,
    OnlineAudio(TrackId),
    Favorite,
    Playlist,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OperationActivity {
    pub kind: OperationKind,
    pub started_at_ms: u64,
    pub progress: Option<f32>,
    pub processed: Option<usize>,
}

impl OperationActivity {
    pub fn elapsed_ms(&self, clock_ms: u64) -> u32 {
        clock_ms
            .saturating_sub(self.started_at_ms)
            .min(u64::from(u32::MAX)) as u32
    }
}

#[derive(Debug, Default)]
pub struct OperationTracker {
    clock_ms: u64,
    activities: Vec<OperationActivity>,
}

impl OperationTracker {
    pub fn tick(&mut self, delta_ms: u32) {
        self.clock_ms = self.clock_ms.saturating_add(u64::from(delta_ms));
    }

    pub fn clock_ms(&self) -> u64 {
        self.clock_ms
    }

    pub fn begin(&mut self, kind: OperationKind) {
        if self.activities.iter().any(|activity| activity.kind == kind) {
            return;
        }
        self.activities.push(OperationActivity {
            kind,
            started_at_ms: self.clock_ms,
            progress: None,
            processed: None,
        });
    }

    pub fn set_processed(&mut self, kind: OperationKind, processed: Option<usize>) {
        if let Some(activity) = self
            .activities
            .iter_mut()
            .find(|activity| activity.kind == kind)
        {
            activity.processed = processed;
        }
    }

    pub fn finish(&mut self, kind: OperationKind) {
        self.activities.retain(|activity| activity.kind != kind);
    }

    pub fn visible_activities(&self) -> impl Iterator<Item = &OperationActivity> {
        self.activities
            .iter()
            .filter(|activity| activity.elapsed_ms(self.clock_ms) >= OPERATION_VISIBLE_DELAY_MS)
    }

    pub fn has_visible(&self) -> bool {
        self.visible_activities().next().is_some()
    }
}

pub fn operation_segments(
    progress: Option<f32>,
    elapsed_ms: u64,
    segment_count: usize,
) -> Vec<bool> {
    if segment_count == 0 {
        return Vec::new();
    }
    if let Some(progress) = progress {
        let filled = (progress.clamp(0.0, 1.0) * segment_count as f32).ceil() as usize;
        return (0..segment_count).map(|index| index < filled).collect();
    }
    let window = (segment_count / 3).max(1);
    let travel = segment_count.saturating_sub(1);
    let (phase, cycle) = if travel == 0 {
        (0, 1)
    } else {
        let cycle = travel * 2;
        (((elapsed_ms / 80) as usize) % cycle, cycle)
    };
    let start = if phase <= travel { phase } else { cycle - phase };
    (0..segment_count)
        .map(|index| index >= start && index < start + window)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instant_operations_never_become_visible() {
        let mut tracker = OperationTracker::default();
        tracker.begin(OperationKind::Favorite);
        tracker.finish(OperationKind::Favorite);
        assert!(!tracker.has_visible());
        tracker.tick(500);
        assert!(!tracker.has_visible());
    }

    #[test]
    fn operations_appear_after_delay_and_finish_cleanly() {
        let mut tracker = OperationTracker::default();
        tracker.begin(OperationKind::Scan);
        tracker.tick(OPERATION_VISIBLE_DELAY_MS - 1);
        assert!(!tracker.has_visible());
        tracker.tick(1);
        assert!(tracker.has_visible());
        assert_eq!(tracker.visible_activities().count(), 1);
        tracker.finish(OperationKind::Scan);
        assert!(!tracker.has_visible());
    }

    #[test]
    fn progress_and_indeterminate_segments_stay_bounded() {
        assert_eq!(operation_segments(Some(0.0), 0, 4), vec![false; 4]);
        assert_eq!(operation_segments(Some(0.5), 0, 4), vec![true, true, false, false]);
        assert_eq!(operation_segments(Some(1.0), 0, 4), vec![true; 4]);
        for elapsed in 0..2_000 {
            let segments = operation_segments(None, elapsed, 18);
            assert_eq!(segments.len(), 18);
            assert!(segments.iter().any(|active| *active));
            assert!(segments.iter().filter(|active| **active).count() <= 6);
        }
        assert!(operation_segments(None, 0, 0).is_empty());
    }
}
