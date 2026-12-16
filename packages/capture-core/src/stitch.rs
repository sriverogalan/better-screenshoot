//! Stitches a sequence of scrolled screenshots into one tall image.
//!
//! While capturing a long page the app takes one frame per scroll step. Consecutive
//! frames overlap by an unknown amount, so each new frame is matched against the
//! bottom of what has been stitched so far: the largest suffix/prefix pair that
//! matches well is the overlap, and only the rows below it are appended.

use image::{GenericImageView, Rgba, RgbaImage};

/// Columns in a row signature. Enough to tell body text apart without being exact.
const SIGNATURE_COLUMNS: u32 = 64;
/// Rows sampled when scoring a candidate overlap.
const SAMPLE_ROWS: usize = 14;
/// Mean absolute difference (0..=255) under which two rows are considered the same.
const MATCH_TOLERANCE: f32 = 6.0;
/// Largest overlap we try, as a fraction of the incoming frame height.
const MAX_OVERLAP_RATIO: f64 = 0.99;
/// Smallest overlap we accept, in rows. Anything less means the scroll jumped.
const MIN_OVERLAP_ROWS: usize = 8;

/// What happened to the frame handed to [`ScrollStitcher::push`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushOutcome {
    /// Rows were appended; the value is how many new rows the image grew by.
    Appended(usize),
    /// The frame adds nothing new (the page did not scroll).
    Duplicate,
    /// The frame shares no usable overlap with the stitched image.
    NoOverlap,
}

/// Incrementally builds a tall image out of overlapping frames.
pub struct ScrollStitcher {
    image: RgbaImage,
    signatures: Vec<Vec<f32>>,
}

impl ScrollStitcher {
    pub fn new(first: RgbaImage) -> Self {
        let signatures = row_signatures(&first);
        Self {
            image: first,
            signatures,
        }
    }

    pub fn image(&self) -> &RgbaImage {
        &self.image
    }

    pub fn height(&self) -> u32 {
        self.image.height()
    }

    pub fn width(&self) -> u32 {
        self.image.width()
    }

    /// Appends the new rows of `frame`, if it shares an overlap with the image.
    pub fn push(&mut self, frame: &RgbaImage) -> PushOutcome {
        if frame.width() != self.image.width() || frame.height() == 0 {
            return PushOutcome::NoOverlap;
        }

        if self.is_exact_tail(frame) {
            return PushOutcome::Duplicate;
        }

        let signature = row_signatures(frame);
        let Some(overlap) = find_overlap(&self.signatures, &signature) else {
            return PushOutcome::NoOverlap;
        };

        let appended = signature.len() - overlap;
        if appended == 0 {
            return PushOutcome::Duplicate;
        }

        let mut combined = RgbaImage::new(self.image.width(), self.image.height() + appended as u32);
        image::imageops::overlay(&mut combined, &self.image, 0, 0);
        let target_y = self.image.height() as i64;
        image::imageops::overlay(
            &mut combined,
            &frame.view(0, overlap as u32, frame.width(), appended as u32).to_image(),
            0,
            target_y,
        );

        self.signatures
            .extend(signature.iter().skip(overlap).cloned());
        self.image = combined;
        PushOutcome::Appended(appended)
    }

    /// Pixel-identical repeat of the bottom of the stitched image: the page did not scroll.
    fn is_exact_tail(&self, frame: &RgbaImage) -> bool {
        if self.image.height() < frame.height() {
            return false;
        }
        let top = self.image.height() - frame.height();
        let tail = self
            .image
            .view(0, top, self.image.width(), frame.height())
            .to_image();
        tail.as_raw() == frame.as_raw()
    }
}

/// Stitches `frames` in order. Returns `None` when there is nothing to stitch.
pub fn stitch_frames(frames: Vec<RgbaImage>) -> Option<RgbaImage> {
    let mut frames = frames.into_iter();
    let first = frames.next()?;
    let mut stitcher = ScrollStitcher::new(first);
    for frame in frames {
        stitcher.push(&frame);
    }
    Some(stitcher.image)
}

/// Per-row luminance profile, `SIGNATURE_COLUMNS` buckets wide.
fn row_signatures(image: &RgbaImage) -> Vec<Vec<f32>> {
    let width = image.width().max(1);
    (0..image.height())
        .map(|y| {
            (0..SIGNATURE_COLUMNS)
                .map(|bucket| {
                    let start = (width as u64 * bucket as u64 / SIGNATURE_COLUMNS as u64) as u32;
                    let end = (width as u64 * (bucket as u64 + 1) / SIGNATURE_COLUMNS as u64)
                        .max(start as u64 + 1) as u32;
                    let end = end.min(width);
                    let mut sum = 0f32;
                    let mut count = 0f32;
                    for x in start..end {
                        let Rgba([r, g, b, _]) = *image.get_pixel(x, y);
                        sum += luminance(r, g, b);
                        count += 1.0;
                    }
                    if count > 0.0 {
                        sum / count
                    } else {
                        0.0
                    }
                })
                .collect()
        })
        .collect()
}

fn luminance(r: u8, g: u8, b: u8) -> f32 {
    0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32
}

/// Mean absolute difference between the last `count` rows of `stitched` and the first
/// `count` rows of `frame`, sampling up to `SAMPLE_ROWS` rows.
fn overlap_error(stitched: &[Vec<f32>], frame: &[Vec<f32>], count: usize) -> f32 {
    if count == 0 || count > stitched.len() || count > frame.len() {
        return f32::MAX;
    }

    let samples = count.min(SAMPLE_ROWS);
    let mut total = 0f32;
    let mut sampled = 0f32;

    for sample in 0..samples {
        // Spread the samples across the candidate overlap, always including both ends.
        let offset = if samples == 1 {
            0
        } else {
            sample * (count - 1) / (samples - 1)
        };
        let a = &stitched[stitched.len() - count + offset];
        let b = &frame[offset];
        let row_error: f32 = a
            .iter()
            .zip(b.iter())
            .map(|(left, right)| (left - right).abs())
            .sum::<f32>()
            / a.len() as f32;
        total += row_error;
        sampled += 1.0;
    }

    total / sampled
}

/// Finds the overlap whose rows match, requiring it to be unambiguous: when several
/// offsets look equally good (uniform backgrounds, repeated patterns) no overlap is
/// returned, because guessing would append content at the wrong place.
fn find_overlap(stitched: &[Vec<f32>], frame: &[Vec<f32>]) -> Option<usize> {
    let max_overlap = ((frame.len() as f64 * MAX_OVERLAP_RATIO) as usize)
        .min(stitched.len())
        .min(frame.len());
    let min_overlap = MIN_OVERLAP_ROWS.min(max_overlap);
    if max_overlap < min_overlap {
        return None;
    }

    let errors: Vec<(usize, f32)> = (min_overlap..=max_overlap)
        .map(|count| (count, overlap_error(stitched, frame, count)))
        .collect();

    let (best_count, best_error) = *errors
        .iter()
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))?;

    if best_error > MATCH_TOLERANCE {
        return None;
    }

    // Another offset that matches nearly as well means this one is a guess, not a match.
    let rival = errors
        .iter()
        .filter(|(count, _)| count.abs_diff(best_count) > 2)
        .map(|(_, error)| *error)
        .fold(f32::MAX, f32::min);
    if rival <= 1.0 {
        return None;
    }

    Some(best_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tall test image where every row is a distinct solid color, so a match is unambiguous.
    fn tall_image(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |_x, y| {
            let mut hash = y.wrapping_mul(2_654_435_761);
            hash ^= hash >> 13;
            hash = hash.wrapping_mul(1_274_126_177);
            hash ^= hash >> 16;
            Rgba([
                (hash & 0xFF) as u8,
                ((hash >> 8) & 0xFF) as u8,
                ((hash >> 16) & 0xFF) as u8,
                255,
            ])
        })
    }

    fn slice(image: &RgbaImage, top: u32, height: u32) -> RgbaImage {
        image.view(0, top, image.width(), height).to_image()
    }

    #[test]
    fn stitches_frames_back_into_the_original_image() {
        let original = tall_image(40, 300);
        let frames = vec![
            slice(&original, 0, 120),
            slice(&original, 80, 120),
            slice(&original, 160, 140),
        ];

        let stitched = stitch_frames(frames).expect("stitched");
        assert_eq!(stitched.width(), original.width());
        assert_eq!(stitched.height(), original.height());
        assert!(stitched.as_raw() == original.as_raw());
    }

    #[test]
    fn ignores_a_frame_that_did_not_scroll() {
        let original = tall_image(40, 200);
        let first = slice(&original, 0, 100);
        let mut stitcher = ScrollStitcher::new(first.clone());

        assert_eq!(stitcher.push(&first), PushOutcome::Duplicate);
        assert_eq!(stitcher.height(), 100);
    }

    #[test]
    fn rejects_a_frame_with_no_overlap() {
        let original = tall_image(40, 300);
        let mut stitcher = ScrollStitcher::new(slice(&original, 0, 100));

        // Completely unrelated content.
        let unrelated = RgbaImage::from_fn(40, 100, |_, y| {
            let value = 255u8.saturating_sub((y * 2) as u8);
            Rgba([value, value, value, 255])
        });
        assert_eq!(stitcher.push(&unrelated), PushOutcome::NoOverlap);
        assert_eq!(stitcher.height(), 100);
    }

    #[test]
    fn rejects_frames_of_a_different_width() {
        let original = tall_image(40, 200);
        let mut stitcher = ScrollStitcher::new(slice(&original, 0, 100));
        let narrow = tall_image(30, 100);
        assert_eq!(stitcher.push(&narrow), PushOutcome::NoOverlap);
    }

    #[test]
    fn appended_rows_are_only_the_new_content() {
        let original = tall_image(40, 400);
        let mut stitcher = ScrollStitcher::new(slice(&original, 0, 100));
        let next = slice(&original, 60, 100);

        assert_eq!(stitcher.push(&next), PushOutcome::Appended(60));
        assert_eq!(stitcher.height(), 160);
    }

    #[test]
    fn uniform_frames_never_append_at_an_arbitrary_offset() {
        // Every offset looks equally good here, so the stitcher must not guess.
        let flat = RgbaImage::from_pixel(40, 100, Rgba([255, 255, 255, 255]));
        let mut stitcher = ScrollStitcher::new(flat.clone());

        assert_eq!(stitcher.push(&flat), PushOutcome::Duplicate);
        assert_eq!(stitcher.height(), 100);

        let white_tail = RgbaImage::from_fn(40, 100, |_, y| {
            if y < 50 {
                Rgba([255, 255, 255, 255])
            } else {
                Rgba([200, 30, 30, 255])
            }
        });
        assert_eq!(stitcher.push(&white_tail), PushOutcome::NoOverlap);
        assert_eq!(stitcher.height(), 100);
    }
}
