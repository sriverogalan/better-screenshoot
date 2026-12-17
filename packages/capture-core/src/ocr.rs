//! Text recognition (OCR) over a captured PNG.
//!
//! macOS uses the system Vision framework, which runs entirely on-device and needs
//! no extra download or permission. Other platforms report `PlatformNotSupported`
//! so callers can hide the affordance instead of failing mid-action.

use crate::error::CaptureResult;

/// One recognized piece of text with its normalized bounding box.
///
/// Coordinates follow Vision's convention: origin at the bottom-left of the image,
/// both axes in `0.0..=1.0` relative to the image size.
#[derive(Debug, Clone, PartialEq)]
pub struct OcrBlock {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OcrResult {
    /// Reading-order text, ready to paste.
    pub text: String,
    pub blocks: Vec<OcrBlock>,
}

impl OcrResult {
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty()
    }
}

/// Fraction of a line's height two blocks may differ vertically and still share a line.
const LINE_TOLERANCE: f64 = 0.6;
/// Extra vertical space (in line heights) that starts a new paragraph.
const PARAGRAPH_GAP: f64 = 0.9;

/// Turns Vision blocks into reading-order text.
///
/// Vision returns one observation per text run in no guaranteed order, so this groups
/// them into visual lines first (top to bottom) and then sorts each line left to right.
/// Paragraphs are separated by a blank line when the vertical gap between two lines is
/// clearly larger than a normal line spacing.
pub fn layout_blocks(blocks: &[OcrBlock]) -> String {
    let mut ordered: Vec<&OcrBlock> = blocks
        .iter()
        .filter(|block| !block.text.trim().is_empty())
        .collect();
    if ordered.is_empty() {
        return String::new();
    }

    // Vision's y grows upwards, so a smaller distance from the top of the image is higher.
    ordered.sort_by(|a, b| {
        let a_top = block_top(a);
        let b_top = block_top(b);
        a_top
            .partial_cmp(&b_top)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut lines: Vec<Vec<&OcrBlock>> = Vec::new();
    let mut line_centers: Vec<f64> = Vec::new();
    let mut line_heights: Vec<f64> = Vec::new();

    for block in ordered {
        let center = block_center(block);
        let height = block.height.max(f64::EPSILON);

        let mut matched = None;
        for (index, line_center) in line_centers.iter().enumerate() {
            let tolerance = line_heights[index].max(height) * LINE_TOLERANCE;
            if (center - line_center).abs() <= tolerance {
                matched = Some(index);
                break;
            }
        }

        match matched {
            Some(index) => {
                lines[index].push(block);
                let count = lines[index].len() as f64;
                line_centers[index] = (line_centers[index] * (count - 1.0) + center) / count;
                line_heights[index] = line_heights[index].max(height);
            }
            None => {
                lines.push(vec![block]);
                line_centers.push(center);
                line_heights.push(height);
            }
        }
    }

    let mut output = String::new();
    let mut previous_top: Option<f64> = None;
    let mut previous_height = 0.0;

    for (index, line) in lines.iter_mut().enumerate() {
        line.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
        let text = line
            .iter()
            .map(|block| block.text.trim())
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if text.is_empty() {
            continue;
        }

        let top = block_top(line[0]);
        if let Some(previous) = previous_top {
            if index > 0 {
                // Lines are visited top to bottom, so `top` grows between lines.
                let gap = (top - previous) - previous_height;
                if gap > previous_height.max(line_heights[index]) * PARAGRAPH_GAP {
                    output.push('\n');
                }
            }
            output.push('\n');
        }

        output.push_str(&text);
        previous_top = Some(top);
        previous_height = line_heights[index];
    }

    output
}

fn block_top(block: &OcrBlock) -> f64 {
    1.0 - block.y - block.height
}

fn block_center(block: &OcrBlock) -> f64 {
    block.y + block.height / 2.0
}

/// Tallest strip handed to the recognizer in one go, in pixels.
///
/// Vision shrinks its input, so a long scrolling capture read in one go comes back
/// with no text at all.
const STRIP_HEIGHT: usize = 2400;
/// Extra pixels read above and below a strip, so a line on the seam is seen whole.
const STRIP_MARGIN: usize = 160;

/// A horizontal slice of the image, in pixels from its top.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Strip {
    /// Rows whose text this strip is responsible for.
    own_top: usize,
    own_bottom: usize,
    /// Rows actually read.
    top: usize,
    bottom: usize,
}

fn strips(height: usize) -> Vec<Strip> {
    let count = height.div_ceil(STRIP_HEIGHT).max(1);
    (0..count)
        .map(|index| {
            let own_top = height * index / count;
            let own_bottom = height * (index + 1) / count;
            Strip {
                own_top,
                own_bottom,
                top: own_top.saturating_sub(STRIP_MARGIN),
                bottom: (own_bottom + STRIP_MARGIN).min(height),
            }
        })
        .collect()
}

/// Moves a block from strip coordinates to image coordinates, or drops it when the
/// neighbouring strip is the one that owns it.
fn place_block(block: OcrBlock, strip: Strip, height: usize) -> Option<OcrBlock> {
    let total = height as f64;
    let strip_height = (strip.bottom - strip.top) as f64;
    let y = (total - strip.bottom as f64 + block.y * strip_height) / total;
    let placed = OcrBlock {
        y,
        height: block.height * strip_height / total,
        ..block
    };
    let center = (1.0 - block_center(&placed)) * total;
    let owned = center >= strip.own_top as f64
        && (center < strip.own_bottom as f64 || strip.own_bottom == height);
    owned.then_some(placed)
}

/// Recognizes text in a PNG and returns it in reading order.
pub fn recognize_png(png: &[u8]) -> CaptureResult<OcrResult> {
    let blocks = platform::recognize_png(png)?;
    let text = layout_blocks(&blocks);
    Ok(OcrResult { text, blocks })
}

/// `true` when the running platform can extract text from a capture.
pub const fn is_supported() -> bool {
    cfg!(target_os = "macos")
}

#[cfg(target_os = "macos")]
mod platform {
    use objc2::rc::autoreleasepool;
    use objc2::AnyThread;
    use objc2_core_foundation::{CFData, CGPoint, CGRect, CGSize};
    use objc2_core_graphics::CGImage;
    use objc2_foundation::{NSArray, NSDictionary};
    use objc2_image_io::CGImageSource;
    use objc2_vision::{
        VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
    };

    use super::{place_block, strips, OcrBlock};
    use crate::error::{CaptureError, CaptureResult};

    pub fn recognize_png(png: &[u8]) -> CaptureResult<Vec<OcrBlock>> {
        if png.is_empty() {
            return Err(CaptureError::CaptureFailed("empty capture".into()));
        }

        autoreleasepool(|_| {
            let data = unsafe { CFData::new(None, png.as_ptr(), png.len() as isize) }
                .ok_or_else(|| CaptureError::CaptureFailed("could not read capture data".into()))?;

            let source = unsafe { CGImageSource::with_data(&data, None) }
                .ok_or_else(|| CaptureError::CaptureFailed("could not decode capture".into()))?;

            let image = unsafe { source.image_at_index(0, None) }
                .ok_or_else(|| CaptureError::CaptureFailed("could not decode capture".into()))?;

            let width = CGImage::width(Some(&image));
            let height = CGImage::height(Some(&image));
            let strips = strips(height);
            if strips.len() == 1 {
                return recognize_image(&image);
            }

            let mut blocks = Vec::new();
            for strip in strips {
                let rect = CGRect::new(
                    CGPoint::new(0.0, strip.top as f64),
                    CGSize::new(width as f64, (strip.bottom - strip.top) as f64),
                );
                let part = CGImage::with_image_in_rect(Some(&image), rect).ok_or_else(|| {
                    CaptureError::CaptureFailed("could not decode capture".into())
                })?;
                let found = autoreleasepool(|_| recognize_image(&part))?;
                blocks.extend(
                    found
                        .into_iter()
                        .filter_map(|block| place_block(block, strip, height)),
                );
            }
            Ok(blocks)
        })
    }

    fn recognize_image(image: &CGImage) -> CaptureResult<Vec<OcrBlock>> {
        let options = NSDictionary::new();
        let handler = unsafe {
            VNImageRequestHandler::initWithCGImage_options(
                VNImageRequestHandler::alloc(),
                image,
                &options,
            )
        };

        let request = VNRecognizeTextRequest::new();
        request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
        request.setUsesLanguageCorrection(true);
        request.setAutomaticallyDetectsLanguage(true);

        let as_request: objc2::rc::Retained<VNRequest> = request.clone().into_super().into_super();
        let requests = NSArray::from_retained_slice(&[as_request]);

        handler
            .performRequests_error(&requests)
            .map_err(|error| CaptureError::CaptureFailed(error.to_string()))?;

        let observations = request
            .results()
            .ok_or_else(|| CaptureError::CaptureFailed("no text results".into()))?;

        let mut blocks = Vec::new();
        for observation in observations.iter() {
            let Some(candidate) = observation.topCandidates(1).iter().next() else {
                continue;
            };
            let rect = unsafe { observation.boundingBox() };
            let text = candidate.string().to_string();
            if text.trim().is_empty() {
                continue;
            }
            blocks.push(OcrBlock {
                text,
                x: rect.origin.x,
                y: rect.origin.y,
                width: rect.size.width,
                height: rect.size.height,
            });
        }

        Ok(blocks)
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::OcrBlock;
    use crate::error::{CaptureError, CaptureResult};

    pub fn recognize_png(_png: &[u8]) -> CaptureResult<Vec<OcrBlock>> {
        Err(CaptureError::PlatformNotSupported(
            "text recognition is only available on macOS".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(text: &str, x: f64, y: f64, width: f64, height: f64) -> OcrBlock {
        OcrBlock {
            text: text.into(),
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn joins_blocks_that_share_a_line() {
        // Same baseline, second block to the right.
        let blocks = vec![
            block("Hello", 0.10, 0.50, 0.20, 0.06),
            block("world", 0.35, 0.50, 0.20, 0.06),
        ];
        assert_eq!(layout_blocks(&blocks), "Hello world");
    }

    #[test]
    fn orders_lines_top_to_bottom_even_when_vision_returns_them_unordered() {
        let blocks = vec![
            block("second", 0.10, 0.50, 0.20, 0.06),
            block("first", 0.10, 0.60, 0.20, 0.06),
        ];
        assert_eq!(layout_blocks(&blocks), "first\nsecond");
    }

    #[test]
    fn sorts_blocks_left_to_right_within_a_line() {
        let blocks = vec![
            block("world", 0.40, 0.50, 0.20, 0.06),
            block("hello", 0.10, 0.50, 0.22, 0.06),
        ];
        assert_eq!(layout_blocks(&blocks), "hello world");
    }

    #[test]
    fn separates_paragraphs_with_a_blank_line() {
        let blocks = vec![
            block("Title", 0.10, 0.85, 0.30, 0.08),
            block("Body line", 0.10, 0.55, 0.40, 0.05),
            block("Body line 2", 0.10, 0.47, 0.42, 0.05),
        ];
        assert_eq!(layout_blocks(&blocks), "Title\n\nBody line\nBody line 2");
    }

    #[test]
    fn ignores_blank_blocks() {
        let blocks = vec![block("   ", 0.1, 0.5, 0.1, 0.05)];
        assert_eq!(layout_blocks(&blocks), "");
    }

    #[test]
    fn a_normal_capture_is_read_in_one_go() {
        assert_eq!(strips(2234).len(), 1);
        assert_eq!(strips(0).len(), 1);
    }

    #[test]
    fn strips_cover_a_long_capture_without_gaps() {
        let height = 20_393;
        let all = strips(height);
        assert_eq!(all[0].own_top, 0);
        assert_eq!(all.last().unwrap().own_bottom, height);
        for pair in all.windows(2) {
            assert_eq!(pair[0].own_bottom, pair[1].own_top);
            assert!(pair[0].bottom > pair[1].top);
        }
    }

    #[test]
    fn a_line_on_the_seam_is_kept_exactly_once() {
        let height = 4_800;
        let all = strips(height);
        assert_eq!(all.len(), 2);
        // The same 40 px line, centred 10 px below the seam, as each strip sees it.
        let seen = |strip: Strip| {
            let strip_height = (strip.bottom - strip.top) as f64;
            let bottom = 2_430.0;
            block(
                "seam",
                0.1,
                (strip.bottom as f64 - bottom) / strip_height,
                0.5,
                40.0 / strip_height,
            )
        };
        let kept: Vec<_> = all
            .iter()
            .filter_map(|strip| place_block(seen(*strip), *strip, height))
            .collect();
        assert_eq!(kept.len(), 1);
        assert!((block_center(&kept[0]) - (1.0 - 2_410.0 / 4_800.0)).abs() < 1e-9);
    }

    #[test]
    fn empty_input_produces_empty_text() {
        let result = OcrResult {
            text: layout_blocks(&[]),
            blocks: Vec::new(),
        };
        assert!(result.is_empty());
    }
}
