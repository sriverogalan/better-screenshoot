use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::imageops::FilterType as ResizeFilter;
use image::{ExtendedColorType, ImageEncoder, ImageFormat};

use crate::error::{CaptureError, CaptureResult};
use crate::types::CaptureImage;

const PREVIEW_MAX_WIDTH: u32 = 1600;
const PREVIEW_JPEG_QUALITY: u8 = 72;

pub fn encode_png_fast(image: image::RgbaImage) -> CaptureResult<CaptureImage> {
    let width = image.width();
    let height = image.height();
    let mut buffer = Vec::new();
    let mut writer = Cursor::new(&mut buffer);
    let encoder = PngEncoder::new_with_quality(
        &mut writer,
        CompressionType::Fast,
        // Unfiltered screenshots came out at tens of megabytes. Paeth costs a few
        // milliseconds and makes the same image about 25 times smaller.
        FilterType::Paeth,
    );
    encoder
        .write_image(
            image.as_raw(),
            width,
            height,
            ExtendedColorType::Rgba8,
        )
        .map_err(|e| CaptureError::CaptureFailed(e.to_string()))?;

    Ok(CaptureImage {
        width,
        height,
        png_bytes: buffer,
        rgba_bytes: Vec::new(),
    })
}

pub fn encode_png(image: image::RgbaImage) -> CaptureResult<CaptureImage> {
    encode_png_fast(image)
}

pub fn downscale_for_preview(image: image::RgbaImage) -> image::RgbaImage {
    if image.width() <= PREVIEW_MAX_WIDTH {
        return image;
    }

    let ratio = PREVIEW_MAX_WIDTH as f32 / image.width() as f32;
    let target_height = (image.height() as f32 * ratio).round().max(1.0) as u32;
    image::imageops::resize(
        &image,
        PREVIEW_MAX_WIDTH,
        target_height,
        ResizeFilter::Triangle,
    )
}

pub const EXPORT_JPEG_QUALITY: u8 = 82;

pub fn encode_jpeg_quality(image: &image::RgbaImage, quality: u8) -> CaptureResult<Vec<u8>> {
    let rgb = image::DynamicImage::ImageRgba8(image.clone()).into_rgb8();
    let mut buffer = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut buffer, quality.clamp(1, 100));
    encoder
        .encode(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            ExtendedColorType::Rgb8,
        )
        .map_err(|e| CaptureError::CaptureFailed(e.to_string()))?;
    Ok(buffer)
}

pub fn encode_jpeg_preview(image: &image::RgbaImage) -> CaptureResult<Vec<u8>> {
    encode_jpeg_quality(image, PREVIEW_JPEG_QUALITY)
}

pub fn jpeg_from_png_bytes(png_bytes: &[u8], quality: u8) -> CaptureResult<Vec<u8>> {
    let img = image::load_from_memory(png_bytes)
        .map_err(|e| CaptureError::CaptureFailed(e.to_string()))?;
    encode_jpeg_quality(&img.to_rgba8(), quality)
}

pub fn encode_cropped_png(cropped: image::RgbaImage) -> CaptureResult<CaptureImage> {
    let width = cropped.width();
    let height = cropped.height();
    let mut buffer = Vec::new();
    cropped
        .write_to(&mut Cursor::new(&mut buffer), ImageFormat::Png)
        .map_err(|e| CaptureError::CaptureFailed(e.to_string()))?;

    Ok(CaptureImage {
        width,
        height,
        png_bytes: buffer,
        rgba_bytes: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `BS_PROBE_PNG=file cargo test --release -- --ignored --nocapture filters`
    #[test]
    #[ignore]
    fn compare_png_filters() {
        let Ok(path) = std::env::var("BS_PROBE_PNG") else { return };
        let image = image::open(path).unwrap().to_rgba8();
        for (name, filter) in [
            ("none", FilterType::NoFilter),
            ("sub", FilterType::Sub),
            ("up", FilterType::Up),
            ("paeth", FilterType::Paeth),
            ("adaptive", FilterType::Adaptive),
        ] {
            let start = std::time::Instant::now();
            let mut buffer = Vec::new();
            PngEncoder::new_with_quality(&mut buffer, CompressionType::Fast, filter)
                .write_image(image.as_raw(), image.width(), image.height(), ExtendedColorType::Rgba8)
                .unwrap();
            println!("{name}: {} KB in {:?}", buffer.len() / 1024, start.elapsed());
        }
    }
}
