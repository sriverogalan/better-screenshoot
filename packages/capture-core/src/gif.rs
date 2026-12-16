//! Encodes a sequence of frames as an animated GIF.
//!
//! GIF is 8-bit and size-limited (65535 px per side), so frames are scaled down to a
//! sensible sharing size and encoded with a fixed, uniform frame delay. The result is
//! meant for quick demos and bug reports, not for high-fidelity recording.

use std::io::Cursor;

use image::codecs::gif::{GifEncoder, Repeat};
use image::imageops::FilterType;
use image::{Delay, Frame, RgbaImage};

use crate::error::{CaptureError, CaptureResult};

/// Longest side used for the exported GIF. Keeps files small and inside the format limit.
pub const GIF_MAX_SIDE: u32 = 1000;
/// Frames per second stored in the file.
pub const GIF_FPS: u32 = 10;

/// Encodes `frames` as a looping GIF.
///
/// Every frame is resized to the same size before encoding, so a capture that changed
/// size mid-recording still produces a valid file.
pub fn encode_gif(frames: &[RgbaImage]) -> CaptureResult<Vec<u8>> {
    let frames: Vec<&RgbaImage> = frames.iter().filter(|frame| frame.width() > 0).collect();
    if frames.is_empty() {
        return Err(CaptureError::CaptureFailed("no frames to encode".into()));
    }

    let (width, height) = gif_dimensions(frames[0].width(), frames[0].height());
    let delay = Delay::from_saturating_duration(std::time::Duration::from_millis(
        1000 / u64::from(GIF_FPS.max(1)),
    ));

    let mut buffer = Vec::new();
    {
        let mut encoder = GifEncoder::new_with_speed(&mut buffer, 10);
        encoder
            .set_repeat(Repeat::Infinite)
            .map_err(|error| CaptureError::CaptureFailed(error.to_string()))?;
        for frame in frames {
            let scaled = if frame.width() == width && frame.height() == height {
                frame.clone()
            } else {
                image::imageops::resize(frame, width, height, FilterType::Triangle)
            };
            encoder
                .encode_frame(Frame::from_parts(scaled, 0, 0, delay))
                .map_err(|error| CaptureError::CaptureFailed(error.to_string()))?;
        }
    }

    Ok(buffer)
}

/// GIF dimensions, scaled down to [`GIF_MAX_SIDE`] and clamped to the format's 16-bit limit.
fn gif_dimensions(width: u32, height: u32) -> (u32, u32) {
    let longest = width.max(height);
    let (mut scaled_width, mut scaled_height) = if longest > GIF_MAX_SIDE {
        let ratio = GIF_MAX_SIDE as f64 / longest as f64;
        (
            (width as f64 * ratio).round().max(1.0) as u32,
            (height as f64 * ratio).round().max(1.0) as u32,
        )
    } else {
        (width, height)
    };

    // Even dimensions keep scaling predictable for players that expect chroma-friendly sizes.
    if scaled_width > 2 && scaled_width % 2 != 0 {
        scaled_width -= 1;
    }
    if scaled_height > 2 && scaled_height % 2 != 0 {
        scaled_height -= 1;
    }

    (scaled_width.max(1), scaled_height.max(1))
}

/// Reads the frame count from GIF bytes. Used by tests and by callers that want to
/// verify a recording before handing it to the user.
pub fn gif_frame_count(bytes: &[u8]) -> CaptureResult<usize> {
    use image::codecs::gif::GifDecoder;
    use image::AnimationDecoder;

    let decoder = GifDecoder::new(Cursor::new(bytes))
        .map_err(|error| CaptureError::CaptureFailed(error.to_string()))?;
    let frames = decoder
        .into_frames()
        .collect_frames()
        .map_err(|error| CaptureError::CaptureFailed(error.to_string()))?;
    Ok(frames.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn frame(width: u32, height: u32, value: u8) -> RgbaImage {
        RgbaImage::from_pixel(width, height, Rgba([value, value, value, 255]))
    }

    #[test]
    fn encodes_every_frame() {
        let frames = vec![
            frame(64, 48, 10),
            frame(64, 48, 120),
            frame(64, 48, 240),
        ];
        let bytes = encode_gif(&frames).expect("encode");
        assert!(bytes.starts_with(b"GIF89a"));
        assert_eq!(gif_frame_count(&bytes).expect("count"), 3);
    }

    #[test]
    fn rejects_an_empty_recording() {
        let error = encode_gif(&[]).expect_err("empty");
        assert!(error.to_string().contains("no frames"));
    }

    #[test]
    fn large_frames_are_scaled_below_the_gif_limit() {
        let frames = vec![frame(GIF_MAX_SIDE * 3, GIF_MAX_SIDE, 90)];
        let bytes = encode_gif(&frames).expect("encode");
        assert_eq!(gif_frame_count(&bytes).expect("count"), 1);
        assert!(bytes.len() < 4 * 1024 * 1024);
    }

    #[test]
    fn frames_of_different_sizes_still_encode() {
        let frames = vec![frame(64, 48, 10), frame(32, 24, 200)];
        let bytes = encode_gif(&frames).expect("encode");
        assert_eq!(gif_frame_count(&bytes).expect("count"), 2);
    }

    #[test]
    fn dimensions_keep_even_values_and_a_positive_size() {
        assert_eq!(gif_dimensions(1, 1), (1, 1));
        assert_eq!(gif_dimensions(0, 0), (1, 1));
        assert_eq!(gif_dimensions(101, 51), (100, 50));
        assert_eq!(gif_dimensions(64, 48), (64, 48));
    }
}
