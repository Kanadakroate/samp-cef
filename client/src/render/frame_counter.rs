use std::time::Instant;

const REFERENCE_FRAMES: u64 = 10;

pub(crate) struct FrameCounter {
    start_at: Instant,
    frames: u64,
}

impl FrameCounter {
    pub(crate) fn new(start_at: Instant) -> Self {
        Self { start_at, frames: 0 }
    }

    pub(crate) fn record_frame(&mut self, now: Instant) -> Option<u64> {
        self.frames += 1;
        if self.frames < REFERENCE_FRAMES {
            return None;
        }

        // Startup can deliver a full batch within one clock millisecond.
        // Keep both the frames and the start time until that batch can be measured.
        let elapsed_ms = now.duration_since(self.start_at).as_millis() as u64;
        let fps = (self.frames * 1000).checked_div(elapsed_ms)?;
        self.frames = 0;
        self.start_at = now;
        Some(fps)
    }
}

#[cfg(test)]
mod frame_counter_tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn fast_loading_frames_are_counted_until_time_advances() {
        let start = Instant::now();
        let mut counter = FrameCounter::new(start);
        for _ in 0..10 {
            assert_eq!(counter.record_frame(start), None);
        }
        assert_eq!(counter.record_frame(start + Duration::from_micros(999)), None);
        assert_eq!(counter.record_frame(start + Duration::from_millis(1)), Some(12_000));
        assert_eq!(counter.frames, 0);
    }

    #[test]
    fn normal_frames_use_independent_ten_frame_samples() {
        let start = Instant::now();
        let mut counter = FrameCounter::new(start);
        for frame in 1..=20 {
            let fps = counter.record_frame(start + Duration::from_millis(frame * 20));
            assert_eq!(fps, if frame % 10 == 0 { Some(50) } else { None });
        }
    }
}
