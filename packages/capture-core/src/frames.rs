//! Frames on their way from the screen to the stitcher. The screen does not wait: what
//! arrives while the last frame is being stitched queues here.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use image::RgbaImage;

use crate::error::{CaptureError, CaptureResult};

/// Most memory waiting frames may take.
const MAX_BYTES: usize = 256 * 1024 * 1024;
/// Frames that may wait, whatever their size.
const MIN_WAITING: usize = 3;
const MAX_WAITING: usize = 12;

/// What came out of a [`FrameQueue`].
#[derive(Debug)]
pub enum Next {
    Frame(RgbaImage),
    /// Nothing changed on screen in the time given.
    Nothing,
    /// There will be no more frames.
    Ended,
}

#[derive(Default)]
struct State {
    /// With the number of each one, counting from 1.
    waiting: VecDeque<(u32, RgbaImage)>,
    /// The number of the last one taken.
    taken: u32,
    ended: bool,
    failed: Option<CaptureError>,
    received: u32,
    skipped: u32,
}

/// A short queue that never blocks the side that fills it.
#[derive(Default)]
pub struct FrameQueue {
    state: Mutex<State>,
    changed: Condvar,
}

impl FrameQueue {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Adds a frame. When there is no room, the one that goes is the one that leaves the
    /// shortest gap: a scroll with fewer frames can be stitched, one with a long jump cannot.
    pub fn push(&self, frame: RgbaImage) {
        let limit = (MAX_BYTES / frame.as_raw().len().max(1)).clamp(MIN_WAITING, MAX_WAITING);
        let mut state = self.state();
        if state.ended {
            return;
        }
        state.received += 1;
        if state.waiting.len() >= limit {
            let number = |index: usize| state.waiting.get(index).map(|(number, _)| *number);
            let gap = |index: usize| {
                let before = index.checked_sub(1).and_then(number).unwrap_or(state.taken);
                number(index + 1).unwrap_or(state.received) - before
            };
            let least = (0..state.waiting.len()).min_by_key(|&index| gap(index));
            if let Some(index) = least {
                state.waiting.remove(index);
                state.skipped += 1;
            }
        }
        let number = state.received;
        state.waiting.push_back((number, frame));
        drop(state);
        self.changed.notify_all();
    }

    /// No more frames will come. Those waiting can still be taken.
    pub fn end(&self) {
        self.state().ended = true;
        self.changed.notify_all();
    }

    /// The same, because of an error, which is given once.
    pub fn fail(&self, error: CaptureError) {
        let mut state = self.state();
        state.ended = true;
        state.failed = Some(error);
        drop(state);
        self.changed.notify_all();
    }

    pub fn has_ended(&self) -> bool {
        self.state().ended
    }

    /// The oldest frame waiting, or the first one to arrive within `wait`.
    pub fn next(&self, wait: Duration) -> CaptureResult<Next> {
        let until = Instant::now() + wait;
        let mut state = self.state();
        loop {
            if let Some((number, frame)) = state.waiting.pop_front() {
                state.taken = number;
                return Ok(Next::Frame(frame));
            }
            if let Some(error) = state.failed.take() {
                return Err(error);
            }
            if state.ended {
                return Ok(Next::Ended);
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(Next::Nothing);
            }
            state = self
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0;
        }
    }

    /// Frames received, and how many of them were dropped for lack of room.
    pub fn counts(&self) -> (u32, u32) {
        let state = self.state();
        (state.received, state.skipped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Duration = Duration::ZERO;

    fn frame(shade: u8) -> RgbaImage {
        RgbaImage::from_pixel(2, 2, image::Rgba([shade, 0, 0, 255]))
    }

    fn shades(queue: &FrameQueue) -> Vec<u8> {
        std::iter::from_fn(|| match queue.next(NOW) {
            Ok(Next::Frame(frame)) => Some(frame.get_pixel(0, 0)[0]),
            _ => None,
        })
        .collect()
    }

    #[test]
    fn frames_come_out_in_order() {
        let queue = FrameQueue::default();
        (0..5).for_each(|shade| queue.push(frame(shade)));
        assert_eq!(shades(&queue), [0, 1, 2, 3, 4]);
        assert!(matches!(queue.next(NOW), Ok(Next::Nothing)));
    }

    #[test]
    fn a_full_queue_leaves_no_long_gap() {
        let queue = FrameQueue::default();
        (0..60).for_each(|shade| queue.push(frame(shade)));
        let left = shades(&queue);
        assert!(left.len() <= MAX_WAITING);
        assert_eq!(left.last(), Some(&59));
        let mut last = 0;
        for shade in left {
            assert!(shade - last <= 10, "{last} to {shade}");
            last = shade;
        }
        let (received, skipped) = queue.counts();
        assert_eq!(received, 60);
        assert!(skipped >= 48);
    }

    #[test]
    fn what_was_waiting_is_given_before_the_end() {
        let queue = FrameQueue::default();
        queue.push(frame(7));
        queue.fail(CaptureError::NoDisplays);
        queue.push(frame(8));
        assert_eq!(shades(&queue), [7]);
        // `shades` took the error.
        assert!(matches!(queue.next(NOW), Ok(Next::Ended)));
    }

    #[test]
    fn a_frame_that_arrives_late_wakes_the_reader() {
        let queue = std::sync::Arc::new(FrameQueue::default());
        let filler = queue.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            filler.push(frame(1));
        });
        assert!(matches!(
            queue.next(Duration::from_secs(5)),
            Ok(Next::Frame(_))
        ));
    }
}
