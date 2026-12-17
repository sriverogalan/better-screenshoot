//! Encodes a recording as an animated GIF, one frame at a time.
//!
//! Frames are written as they arrive, so a long recording never sits in memory. Each
//! frame stores only the rectangle that changed, with unchanged pixels left transparent:
//! screen recordings are mostly still, and this keeps them small enough to share.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::io::Write;
use std::time::Duration;

use color_quant::NeuQuant;
use gif::{DisposalMethod, Encoder, Frame, Repeat};
use image::RgbaImage;

use crate::error::{CaptureError, CaptureResult};

/// Longest side of an exported GIF. Keeps files small and text still readable.
pub const GIF_MAX_SIDE: u32 = 1280;
/// Colour quantiser speed (1 best .. 30 fastest).
const QUANTIZER_SPEED: i32 = 10;
/// Channel difference treated as noise, not as a change.
const NOISE: u8 = 3;
/// How long the last frame stays before the loop starts over.
const LAST_FRAME_HOLD: Duration = Duration::from_millis(700);

fn failed(error: impl ToString) -> CaptureError {
    CaptureError::CaptureFailed(error.to_string())
}

pub struct GifRecorder<W: Write> {
    encoder: Encoder<W>,
    width: u32,
    height: u32,
    /// What a viewer shows after the frames written so far.
    shown: Option<RgbaImage>,
    /// A frame is only written once we know how long it lasted.
    pending: Option<(Frame<'static>, Duration)>,
    /// Centiseconds already written, to keep rounding from drifting.
    written_cs: u64,
    frames: usize,
}

impl<W: Write> GifRecorder<W> {
    pub fn new(writer: W, width: u32, height: u32) -> CaptureResult<Self> {
        if width == 0 || height == 0 || width > GIF_MAX_SIDE || height > GIF_MAX_SIDE {
            return Err(failed("unsupported GIF size"));
        }
        let mut encoder =
            Encoder::new(writer, width as u16, height as u16, &[]).map_err(failed)?;
        encoder.set_repeat(Repeat::Infinite).map_err(failed)?;
        Ok(Self {
            encoder,
            width,
            height,
            shown: None,
            pending: None,
            written_cs: 0,
            frames: 0,
        })
    }

    pub fn frames(&self) -> usize {
        self.frames + usize::from(self.pending.is_some())
    }

    /// Adds the picture that was on screen at `at`, measured from the start.
    pub fn push(&mut self, picture: RgbaImage, at: Duration) -> CaptureResult<()> {
        if picture.dimensions() != (self.width, self.height) {
            return Err(failed("frame size changed"));
        }

        let Some(shown) = self.shown.as_mut() else {
            let mut raw = picture.as_raw().clone();
            opaque(&mut raw);
            let frame = Frame::from_rgba_speed(
                self.width as u16,
                self.height as u16,
                &mut raw,
                QUANTIZER_SPEED,
            );
            self.shown = Some(picture);
            self.pending = Some((keep(frame), Duration::ZERO));
            return Ok(());
        };

        let Some((left, top, width, height)) = changed_area(shown, &picture) else {
            // Nothing moved: the frame on screen simply lasts longer.
            return Ok(());
        };

        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in top..top + height {
            for x in left..left + width {
                let next = *picture.get_pixel(x, y);
                if differs(shown.get_pixel(x, y).0, next.0) {
                    raw.extend_from_slice(&[next[0], next[1], next[2], 255]);
                    shown.put_pixel(x, y, next);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        let mut frame = partial_frame(width as u16, height as u16, &raw);
        frame.left = left as u16;
        frame.top = top as u16;

        self.flush(at)?;
        self.pending = Some((keep(frame), at));
        Ok(())
    }

    /// Writes the last frame and the trailer. Returns the number of frames.
    pub fn finish(mut self, at: Duration) -> CaptureResult<usize> {
        if self.pending.is_none() {
            return Err(failed("no frames to encode"));
        }
        self.flush(at + LAST_FRAME_HOLD)?;
        self.encoder.into_inner().map_err(failed)?;
        Ok(self.frames)
    }

    fn flush(&mut self, until: Duration) -> CaptureResult<()> {
        let Some((mut frame, _since)) = self.pending.take() else {
            return Ok(());
        };
        let target = until.as_millis() as u64 / 10;
        // Viewers replace delays under 2 cs with a slow default.
        let delay = target.saturating_sub(self.written_cs).clamp(2, 6_000);
        self.written_cs += delay;
        frame.delay = delay as u16;
        self.encoder.write_frame(&frame).map_err(failed)?;
        self.frames += 1;
        Ok(())
    }
}

/// A frame of changed pixels among transparent ones.
///
/// The palette comes from the changed pixels alone. Quantised together with the
/// transparent ones, which are usually far more, the palette was spent on them and the
/// changed pixels came out grey.
fn partial_frame(width: u16, height: u16, raw: &[u8]) -> Frame<'static> {
    const TRANSPARENT: u8 = 255;
    let changed: Vec<u8> = raw
        .chunks_exact(4)
        .filter(|pixel| pixel[3] != 0)
        .flatten()
        .copied()
        .collect();

    let mut exact: BTreeMap<[u8; 3], u8> = BTreeMap::new();
    let mut fits = true;
    for pixel in changed.chunks_exact(4) {
        let color = [pixel[0], pixel[1], pixel[2]];
        if exact.contains_key(&color) {
            continue;
        }
        if exact.len() == TRANSPARENT as usize {
            fits = false;
            break;
        }
        exact.insert(color, exact.len() as u8);
    }

    let mut palette = vec![0u8; 256 * 3];
    let buffer: Vec<u8> = if fits {
        for (color, index) in &exact {
            palette[*index as usize * 3..][..3].copy_from_slice(color);
        }
        raw.chunks_exact(4)
            .map(|pixel| match pixel[3] {
                0 => TRANSPARENT,
                _ => exact[&[pixel[0], pixel[1], pixel[2]]],
            })
            .collect()
    } else {
        // Few pixels train the quantiser badly when most of them are skipped.
        let speed = if changed.len() / 4 < 20_000 { 1 } else { QUANTIZER_SPEED };
        let quantizer = NeuQuant::new(speed, TRANSPARENT as usize, &changed);
        let colors = quantizer.color_map_rgb();
        palette[..colors.len()].copy_from_slice(&colors);
        raw.chunks_exact(4)
            .map(|pixel| match pixel[3] {
                0 => TRANSPARENT,
                _ => quantizer.index_of(pixel) as u8,
            })
            .collect()
    };
    Frame {
        width,
        height,
        buffer: Cow::Owned(buffer),
        palette: Some(palette),
        transparent: Some(TRANSPARENT),
        ..Frame::default()
    }
}

fn keep(mut frame: Frame<'_>) -> Frame<'static> {
    frame.dispose = DisposalMethod::Keep;
    Frame {
        buffer: Cow::Owned(frame.buffer.into_owned()),
        palette: frame.palette,
        delay: frame.delay,
        dispose: frame.dispose,
        transparent: frame.transparent,
        needs_user_input: frame.needs_user_input,
        top: frame.top,
        left: frame.left,
        width: frame.width,
        height: frame.height,
        interlaced: frame.interlaced,
    }
}

fn opaque(raw: &mut [u8]) {
    for pixel in raw.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
}

fn differs(a: [u8; 4], b: [u8; 4]) -> bool {
    (0..3).any(|channel| a[channel].abs_diff(b[channel]) > NOISE)
}

/// Smallest rectangle containing every changed pixel: `(left, top, width, height)`.
fn changed_area(old: &RgbaImage, new: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let stride = old.width() as usize * 4;
    let (mut left, mut right) = (u32::MAX, 0);
    let (mut top, mut bottom) = (u32::MAX, 0);
    for (y, (a, b)) in old
        .as_raw()
        .chunks_exact(stride)
        .zip(new.as_raw().chunks_exact(stride))
        .enumerate()
    {
        if a == b {
            continue;
        }
        for (x, (pixel_a, pixel_b)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate() {
            let changed = (0..3).any(|c| pixel_a[c].abs_diff(pixel_b[c]) > NOISE);
            if changed {
                left = left.min(x as u32);
                right = right.max(x as u32);
                top = top.min(y as u32);
                bottom = bottom.max(y as u32);
            }
        }
    }
    (left != u32::MAX).then(|| (left, top, right - left + 1, bottom - top + 1))
}

/// GIF size for a region given in points, scaled down to [`GIF_MAX_SIDE`] if needed.
///
/// Points, not pixels: a Retina recording at full resolution is four times the file for
/// no benefit in a chat window.
pub fn gif_dimensions(width: u32, height: u32) -> (u32, u32) {
    let (width, height) = (width.max(1), height.max(1));
    let ratio = (GIF_MAX_SIDE as f64 / width.max(height) as f64).min(1.0);
    (
        ((width as f64 * ratio).round() as u32).max(1),
        ((height as f64 * ratio).round() as u32).max(1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::codecs::gif::GifDecoder;
    use image::{AnimationDecoder, Rgba};
    use std::io::Cursor;

    fn decode(bytes: &[u8]) -> Vec<image::Frame> {
        GifDecoder::new(Cursor::new(bytes))
            .expect("valid GIF")
            .into_frames()
            .collect_frames()
            .expect("frames")
    }

    fn scene(square_x: u32) -> RgbaImage {
        RgbaImage::from_fn(120, 80, |x, y| {
            if (square_x..square_x + 20).contains(&x) && (30..50).contains(&y) {
                Rgba([220, 40, 40, 255])
            } else {
                Rgba([240, 240, 240, 255])
            }
        })
    }

    fn close(a: &Rgba<u8>, b: &Rgba<u8>) -> bool {
        (0..3).all(|c| a[c].abs_diff(b[c]) < 12)
    }

    #[test]
    fn plays_back_what_was_recorded() {
        let mut bytes = Vec::new();
        let mut gif = GifRecorder::new(&mut bytes, 120, 80).unwrap();
        for (index, x) in [0, 25, 50].into_iter().enumerate() {
            gif.push(scene(x), Duration::from_millis(index as u64 * 100))
                .unwrap();
        }
        assert_eq!(gif.finish(Duration::from_millis(300)).unwrap(), 3);

        let frames = decode(&bytes);
        assert_eq!(frames.len(), 3);
        for (frame, x) in frames.iter().zip([0, 25, 50]) {
            let expected = scene(x);
            assert!(frame
                .buffer()
                .pixels()
                .zip(expected.pixels())
                .all(|(a, b)| close(a, b)));
        }
        let (millis, _) = frames[0].delay().numer_denom_ms();
        assert_eq!(millis, 100);
    }

    #[test]
    fn a_still_screen_extends_the_frame_instead_of_repeating_it() {
        let mut bytes = Vec::new();
        let mut gif = GifRecorder::new(&mut bytes, 120, 80).unwrap();
        for step in 0..10u64 {
            gif.push(scene(0), Duration::from_millis(step * 100)).unwrap();
        }
        gif.push(scene(60), Duration::from_millis(1000)).unwrap();
        assert_eq!(gif.finish(Duration::from_millis(1100)).unwrap(), 2);
        let (millis, _) = decode(&bytes)[0].delay().numer_denom_ms();
        assert_eq!(millis, 1000);
    }

    #[test]
    fn rejects_an_empty_recording() {
        let gif = GifRecorder::new(Vec::new(), 10, 10).unwrap();
        assert!(gif.finish(Duration::ZERO).is_err());
    }

    #[test]
    fn rejects_a_frame_of_another_size() {
        let mut gif = GifRecorder::new(Vec::new(), 10, 10).unwrap();
        assert!(gif.push(RgbaImage::new(11, 10), Duration::ZERO).is_err());
    }

    #[test]
    fn dimensions_keep_the_aspect_ratio_inside_the_limit() {
        assert_eq!(gif_dimensions(0, 0), (1, 1));
        assert_eq!(gif_dimensions(640, 480), (640, 480));
        assert_eq!(gif_dimensions(2560, 1440), (1280, 720));
    }

    /// Worst and mean channel error of every decoded frame against what was recorded.
    fn errors(pictures: &[RgbaImage]) -> Vec<(u8, f64)> {
        let (width, height) = pictures[0].dimensions();
        let mut bytes = Vec::new();
        let mut gif = GifRecorder::new(&mut bytes, width, height).unwrap();
        for (index, picture) in pictures.iter().enumerate() {
            gif.push(picture.clone(), Duration::from_millis(index as u64 * 80))
                .unwrap();
        }
        gif.finish(Duration::from_millis(pictures.len() as u64 * 80))
            .unwrap();
        let frames = decode(&bytes);
        assert_eq!(frames.len(), pictures.len());
        frames
            .iter()
            .zip(pictures)
            .map(|(frame, picture)| {
                let (mut worst, mut sum) = (0, 0u64);
                for (a, b) in frame.buffer().pixels().zip(picture.pixels()) {
                    for channel in 0..3 {
                        let error = a[channel].abs_diff(b[channel]);
                        worst = worst.max(error);
                        sum += error as u64;
                    }
                }
                let samples = (picture.width() * picture.height() * 3) as f64;
                (worst, sum as f64 / samples)
            })
            .collect()
    }

    /// A white page with a small colourful picture in one corner and a dot far from it,
    /// so the rectangle that changed is nearly all unchanged pixels.
    fn sparse(step: u32) -> RgbaImage {
        RgbaImage::from_fn(600, 400, |x, y| {
            if step > 0 && x < 40 && y < 40 {
                Rgba([(x * 6) as u8, (y * 6) as u8, (200 - x * 2 - step) as u8, 255])
            } else if step > 0 && x > 595 && y > 395 {
                Rgba([(step * 40) as u8, 0, 0, 255])
            } else {
                Rgba([250, 250, 250, 255])
            }
        })
    }

    #[test]
    fn a_small_change_in_a_large_area_keeps_its_colours() {
        let pictures = [sparse(0), sparse(1)];
        let (worst, _) = errors(&pictures)[1];
        assert!(worst < 40, "worst channel error: {worst}");
    }

    /// Everything fades at once, as when a dimmed screen becomes clear again.
    #[test]
    fn a_slow_fade_does_not_leave_its_old_brightness_behind() {
        let pictures: Vec<_> = (0..30u32)
            .map(|step| {
                RgbaImage::from_fn(160, 120, |x, y| {
                    let base = 120 + (x * 60 / 160 + y * 40 / 120);
                    let level = (base + step) as u8;
                    Rgba([level, level, level.saturating_sub(10), 255])
                })
            })
            .collect();
        let mut bytes = Vec::new();
        let mut gif = GifRecorder::new(&mut bytes, 160, 120).unwrap();
        for (index, picture) in pictures.iter().enumerate() {
            gif.push(picture.clone(), Duration::from_millis(index as u64 * 80))
                .unwrap();
        }
        gif.finish(Duration::from_secs(3)).unwrap();
        let frames = decode(&bytes);
        let last = frames.last().unwrap().buffer();
        assert!(last
            .pixels()
            .zip(pictures.last().unwrap().pixels())
            .all(|(a, b)| close(a, b)));
    }
}
