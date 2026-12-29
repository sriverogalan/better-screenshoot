//! Text recognition (OCR) over a captured PNG.
//!
//! It uses the macOS Vision framework, which runs entirely on-device and needs
//! no extra download or permission.

mod layout;

use crate::error::CaptureResult;

/// A recognized word and the box around it, in pixels from the top left of the image.
#[derive(Debug, Clone, PartialEq)]
pub struct OcrWord {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OcrLine {
    /// There is a blank line before it in the text.
    pub paragraph_start: bool,
    pub words: Vec<OcrWord>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OcrResult {
    /// Reading-order text, ready to paste.
    pub text: String,
    /// The same text, line by line, with the place of each word.
    pub lines: Vec<OcrLine>,
    /// Size of the image, in pixels.
    pub width: usize,
    pub height: usize,
}

/// Largest part of the image handed to the recognizer in one go, in pixels, margins apart.
///
/// Vision shrinks its input: a dense 5K screen read in one go loses most of its text.
const TILE_WIDTH: usize = 1200;
const TILE_HEIGHT: usize = 1600;
/// Extra pixels read around a tile, so what is on a seam is seen whole. Wider to the
/// sides, because words are longer than they are tall.
const MARGIN_X: usize = 240;
const MARGIN_Y: usize = 160;

/// A word this close to the edge of what was read may be cut.
const EDGE: f64 = 6.0;
/// Two boxes that share more than this part of the smaller one are the same word.
const SAME_WORD: f64 = 0.3;

/// Vision misses letters in small images with small text, and reads them well at twice
/// the size. In larger images it makes no difference.
const SMALL_IMAGE: usize = 600;
const SMALL_TEXT: f64 = 16.0;

/// A range of pixels a tile is responsible for, and the wider one it reads.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Span {
    own_start: usize,
    own_end: usize,
    start: usize,
    end: usize,
}

fn spans(length: usize, size: usize, margin: usize) -> Vec<Span> {
    let count = length.div_ceil(size).max(1);
    (0..count)
        .map(|index| {
            let own_start = length * index / count;
            let own_end = length * (index + 1) / count;
            Span {
                own_start,
                own_end,
                start: own_start.saturating_sub(margin),
                end: (own_end + margin).min(length),
            }
        })
        .collect()
}

impl Span {
    /// Pixels between a point and what the tile is responsible for.
    fn distance(&self, at: f64) -> f64 {
        (self.own_start as f64 - at)
            .max(at - self.own_end as f64)
            .max(0.0)
    }

    /// Whether something touches an edge where the image goes on.
    fn cuts(&self, start: f64, end: f64, length: usize) -> bool {
        (self.start > 0 && start - self.start as f64 <= EDGE)
            || (self.end < length && self.end as f64 - end <= EDGE)
    }
}

/// A word as one tile saw it.
struct Seen {
    word: OcrWord,
    tile: usize,
    cut: bool,
    /// Pixels from its centre to the part the tile is responsible for.
    distance: f64,
}

impl Seen {
    fn new(word: OcrWord, tile: usize, x: Span, y: Span, width: usize, height: usize) -> Self {
        Self {
            tile,
            cut: x.cuts(word.x, word.x + word.width, width)
                || y.cuts(word.y, word.y + word.height, height),
            distance: x
                .distance(word.x + word.width / 2.0)
                .max(y.distance(word.y + word.height / 2.0)),
            word,
        }
    }
}

/// Areas with a word that no tile saw whole, such as a very long address: left, top,
/// right and bottom.
fn cut_everywhere(seen: &[Seen]) -> Vec<[f64; 4]> {
    let whole: Vec<&Seen> = seen.iter().filter(|item| !item.cut).collect();
    let mut areas: Vec<[f64; 4]> = Vec::new();
    let mut parts: Vec<&OcrWord> = seen
        .iter()
        .filter(|item| {
            item.cut
                && !whole
                    .iter()
                    .any(|other| same_place(&other.word, &item.word))
        })
        .map(|item| &item.word)
        .collect();
    parts.sort_by(|a, b| a.x.total_cmp(&b.x));
    for part in parts {
        let (right, bottom) = (part.x + part.width, part.y + part.height);
        let center = part.y + part.height / 2.0;
        let same = areas
            .iter_mut()
            .find(|area| part.x <= area[2] && center > area[1] && center < area[3]);
        match same {
            Some(area) => {
                area[1] = area[1].min(part.y);
                area[2] = area[2].max(right);
                area[3] = area[3].max(bottom);
            }
            None => areas.push([part.x, part.y, right, bottom]),
        }
    }
    areas
}

/// Keeps each word once, as the tile that saw it best did. What only the margin of a tile
/// saw counts too: Vision misses some loose letters depending on what is around them.
fn merge_tiles(mut seen: Vec<Seen>) -> Vec<OcrWord> {
    seen.sort_by(|a, b| a.cut.cmp(&b.cut).then(a.distance.total_cmp(&b.distance)));
    let mut kept: Vec<Seen> = Vec::new();
    for item in seen {
        let repeated = kept
            .iter()
            .any(|other| other.tile != item.tile && same_place(&other.word, &item.word));
        if !repeated {
            kept.push(item);
        }
    }
    kept.into_iter().map(|item| item.word).collect()
}

fn same_place(a: &OcrWord, b: &OcrWord) -> bool {
    let width = (a.x + a.width).min(b.x + b.width) - a.x.max(b.x);
    let height = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
    width > 0.0
        && height > 0.0
        && width * height > SAME_WORD * (a.width * a.height).min(b.width * b.height)
}

/// Words of a line with their place in it, in UTF-16 units, as macOS counts them. Split
/// only at spaces, so addresses and code stay whole.
fn words_utf16(line: &str) -> Vec<(&str, usize, usize)> {
    let mut words = Vec::new();
    let mut offset = 0;
    for piece in line.split_inclusive(char::is_whitespace) {
        let word = piece.trim_end_matches(char::is_whitespace);
        if !word.is_empty() {
            words.push((word, offset, word.encode_utf16().count()));
        }
        offset += piece.encode_utf16().count();
    }
    words
}

fn should_enlarge(width: usize, height: usize, words: &[OcrWord]) -> bool {
    if width.max(height) >= SMALL_IMAGE {
        return false;
    }
    let mut heights: Vec<f64> = words.iter().map(|word| word.height).collect();
    heights.sort_by(f64::total_cmp);
    heights
        .get(heights.len() / 2)
        .is_some_and(|height| *height < SMALL_TEXT)
}

/// Recognizes text in a PNG and returns it in reading order.
pub fn recognize_png(png: &[u8]) -> CaptureResult<OcrResult> {
    let (mut words, width, height) = platform::read_words(png)?;
    if should_enlarge(width, height, &words) {
        words = platform::read_words(&enlarge(png)?)?.0;
        for word in &mut words {
            word.x /= 2.0;
            word.y /= 2.0;
            word.width /= 2.0;
            word.height /= 2.0;
        }
    }
    let lines = layout::layout_words(words);
    Ok(OcrResult {
        text: layout::lines_to_text(&lines),
        lines,
        width,
        height,
    })
}

/// The same picture at twice its size.
fn enlarge(png: &[u8]) -> CaptureResult<Vec<u8>> {
    use image::{imageops::FilterType, ImageFormat};

    let failed = |error: image::ImageError| {
        crate::error::CaptureError::CaptureFailed(format!("could not enlarge capture: {error}"))
    };
    let small = image::load_from_memory_with_format(png, ImageFormat::Png).map_err(failed)?;
    let large = small.resize_exact(
        small.width() * 2,
        small.height() * 2,
        FilterType::CatmullRom,
    );
    let mut bytes = std::io::Cursor::new(Vec::new());
    large
        .write_to(&mut bytes, ImageFormat::Png)
        .map_err(failed)?;
    Ok(bytes.into_inner())
}

#[cfg(target_os = "macos")]
mod platform {
    use objc2::rc::autoreleasepool;
    use objc2::{sel, AnyThread, ClassType};
    use objc2_core_foundation::{CFData, CGPoint, CGRect, CGSize};
    use objc2_core_graphics::CGImage;
    use objc2_foundation::{NSArray, NSDictionary, NSRange};
    use objc2_image_io::CGImageSource;
    use objc2_vision::{
        VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
    };

    use super::{
        cut_everywhere, merge_tiles, spans, words_utf16, OcrWord, Seen, MARGIN_X, MARGIN_Y,
        TILE_HEIGHT, TILE_WIDTH,
    };
    use crate::error::{CaptureError, CaptureResult};

    /// Every word of the image, in no special order, and the size of the image.
    pub fn read_words(png: &[u8]) -> CaptureResult<(Vec<OcrWord>, usize, usize)> {
        if png.is_empty() {
            return Err(CaptureError::CaptureFailed("empty capture".into()));
        }

        autoreleasepool(|_| {
            let undecodable = || CaptureError::CaptureFailed("could not decode capture".into());
            let data = unsafe { CFData::new(None, png.as_ptr(), png.len() as isize) }
                .ok_or_else(|| CaptureError::CaptureFailed("could not read capture data".into()))?;
            let source =
                unsafe { CGImageSource::with_data(&data, None) }.ok_or_else(undecodable)?;
            let image = unsafe { source.image_at_index(0, None) }.ok_or_else(undecodable)?;

            let width = CGImage::width(Some(&image));
            let height = CGImage::height(Some(&image));
            let columns = spans(width, TILE_WIDTH, MARGIN_X);
            let rows = spans(height, TILE_HEIGHT, MARGIN_Y);

            let mut seen = Vec::new();
            for (row, y) in rows.iter().enumerate() {
                for (column, x) in columns.iter().enumerate() {
                    let rect = CGRect::new(
                        CGPoint::new(x.start as f64, y.start as f64),
                        CGSize::new((x.end - x.start) as f64, (y.end - y.start) as f64),
                    );
                    let part =
                        CGImage::with_image_in_rect(Some(&image), rect).ok_or_else(undecodable)?;
                    let words = autoreleasepool(|_| recognize_image(&part, rect))?;
                    let tile = row * columns.len() + column;
                    seen.extend(
                        words
                            .into_iter()
                            .map(|word| Seen::new(word, tile, *x, *y, width, height)),
                    );
                }
            }

            for (index, [left, top, right, bottom]) in cut_everywhere(&seen).into_iter().enumerate()
            {
                // With some of what is around: Vision reads a tight strip worse.
                let margin = (bottom - top) * 2.0;
                let x = (left - margin).max(0.0).floor();
                let y = (top - margin).max(0.0).floor();
                let rect = CGRect::new(
                    CGPoint::new(x, y),
                    CGSize::new(
                        (right + margin).min(width as f64).ceil() - x,
                        (bottom + margin).min(height as f64).ceil() - y,
                    ),
                );
                let part =
                    CGImage::with_image_in_rect(Some(&image), rect).ok_or_else(undecodable)?;
                let words = autoreleasepool(|_| recognize_image(&part, rect))?;
                let tile = columns.len() * rows.len() + index;
                seen.extend(
                    words
                        .into_iter()
                        .filter(|word| {
                            let (x, y) = (word.x + word.width / 2.0, word.y + word.height / 2.0);
                            x > left && x < right && y > top && y < bottom
                        })
                        .map(|word| Seen {
                            word,
                            tile,
                            cut: false,
                            distance: 0.0,
                        }),
                );
            }
            Ok((merge_tiles(seen), width, height))
        })
    }

    /// Reads one part of the image. `place` is where it goes in the whole one.
    fn recognize_image(image: &CGImage, place: CGRect) -> CaptureResult<Vec<OcrWord>> {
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
        // It changes code, addresses and names into words of the dictionary, and prose
        // comes out as well without it.
        request.setUsesLanguageCorrection(false);
        // From macOS 13 on.
        if VNRecognizeTextRequest::class().responds_to(sel!(setAutomaticallyDetectsLanguage:)) {
            request.setAutomaticallyDetectsLanguage(true);
        }

        let as_request: objc2::rc::Retained<VNRequest> = request.clone().into_super().into_super();
        let requests = NSArray::from_retained_slice(&[as_request]);

        handler
            .performRequests_error(&requests)
            .map_err(|error| CaptureError::CaptureFailed(error.to_string()))?;

        let observations = request
            .results()
            .ok_or_else(|| CaptureError::CaptureFailed("no text results".into()))?;

        // Vision counts from the bottom left, from 0 to 1.
        let to_word = |text: &str, rect: CGRect| OcrWord {
            text: text.into(),
            x: place.origin.x + rect.origin.x * place.size.width,
            y: place.origin.y + (1.0 - rect.origin.y - rect.size.height) * place.size.height,
            width: rect.size.width * place.size.width,
            height: rect.size.height * place.size.height,
        };

        let mut words = Vec::new();
        for observation in observations.iter() {
            let Some(candidate) = observation.topCandidates(1).iter().next() else {
                continue;
            };
            let line = unsafe { observation.boundingBox() };
            let text = candidate.string().to_string();
            let total = text.encode_utf16().count().max(1) as f64;
            for (word, start, length) in words_utf16(&text) {
                let range = NSRange::new(start, length);
                let rect = match unsafe { candidate.boundingBoxForRange_error(range) } {
                    Ok(found) => unsafe { found.boundingBox() },
                    // Its share of the line, by number of letters.
                    Err(_) => CGRect::new(
                        CGPoint::new(
                            line.origin.x + line.size.width * start as f64 / total,
                            line.origin.y,
                        ),
                        CGSize::new(line.size.width * length as f64 / total, line.size.height),
                    ),
                };
                words.push(to_word(word, rect));
            }
        }
        Ok(words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, x: f64, y: f64, width: f64, height: f64) -> OcrWord {
        OcrWord {
            text: text.into(),
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn tiles_cover_the_image_without_gaps() {
        for length in [0, 1, 1200, 1201, 5120, 20_393] {
            let all = spans(length, TILE_WIDTH, MARGIN_X);
            assert_eq!(all[0].own_start, 0);
            assert_eq!(all.last().unwrap().own_end, length);
            for pair in all.windows(2) {
                assert_eq!(pair[0].own_end, pair[1].own_start);
                assert!(pair[0].end > pair[1].start);
            }
        }
    }

    /// What the tiles of a 2400 × 3200 image see of a word: only what falls inside.
    fn seen_by_tiles(whole: &OcrWord) -> Vec<Seen> {
        let mut seen = Vec::new();
        for y in spans(3200, TILE_HEIGHT, MARGIN_Y) {
            for x in spans(2400, TILE_WIDTH, MARGIN_X) {
                let left = whole.x.max(x.start as f64);
                let right = (whole.x + whole.width).min(x.end as f64);
                let top = whole.y.max(y.start as f64);
                let bottom = (whole.y + whole.height).min(y.end as f64);
                if right <= left || bottom <= top {
                    continue;
                }
                let is_whole = right - left == whole.width && bottom - top == whole.height;
                let text = if is_whole { "whole" } else { "part" };
                let part = word(text, left, top, right - left, bottom - top);
                seen.push(Seen::new(part, seen.len(), x, y, 2400, 3200));
            }
        }
        seen
    }

    #[test]
    fn a_word_on_a_seam_is_kept_once_and_whole() {
        for whole in [
            // On the vertical seam, on the horizontal one and on both.
            word("", 1190.0, 500.0, 60.0, 30.0),
            word("", 300.0, 1590.0, 60.0, 30.0),
            word("", 1170.0, 1585.0, 60.0, 30.0),
            // A long address, cut for one of the tiles.
            word("", 1000.0, 500.0, 390.0, 30.0),
        ] {
            let kept = merge_tiles(seen_by_tiles(&whole));
            assert_eq!(kept.len(), 1, "{whole:?}");
            assert_eq!(kept[0].text, "whole", "{whole:?}");
        }
    }

    #[test]
    fn keeps_a_loose_letter_that_only_the_tile_beside_it_found() {
        let mut seen = seen_by_tiles(&word("", 1300.0, 500.0, 12.0, 30.0));
        seen.retain(|item| item.distance > 0.0);
        assert_eq!(seen.len(), 1);
        assert_eq!(merge_tiles(seen).len(), 1);
    }

    #[test]
    fn finds_what_no_tile_sees_whole() {
        let address = seen_by_tiles(&word("", 400.0, 500.0, 1500.0, 30.0));
        assert_eq!(
            cut_everywhere(&address),
            vec![[400.0, 500.0, 1900.0, 530.0]]
        );
        let short = seen_by_tiles(&word("", 1100.0, 500.0, 200.0, 30.0));
        assert!(cut_everywhere(&short).is_empty());
    }

    #[test]
    fn words_next_to_each_other_on_a_seam_are_both_kept() {
        let mut seen = seen_by_tiles(&word("", 1120.0, 500.0, 78.0, 30.0));
        seen.extend(seen_by_tiles(&word("", 1204.0, 500.0, 78.0, 30.0)));
        assert_eq!(merge_tiles(seen).len(), 2);
    }

    #[test]
    fn finds_words_after_accents_and_emoji() {
        assert_eq!(
            words_utf16("Año 🎉 http://a.b/c?d=1  fin "),
            vec![
                ("Año", 0, 3),
                ("🎉", 4, 2),
                ("http://a.b/c?d=1", 7, 16),
                ("fin", 25, 3),
            ]
        );
    }

    #[test]
    fn enlarges_only_small_images_with_small_text() {
        let small = [word("a", 0.0, 0.0, 10.0, 12.0)];
        let large = [word("a", 0.0, 0.0, 10.0, 24.0)];
        assert!(should_enlarge(400, 100, &small));
        assert!(!should_enlarge(400, 100, &large));
        assert!(!should_enlarge(1440, 900, &small));
        assert!(!should_enlarge(400, 100, &[]));
    }
}

/// Reading real pictures of text, drawn here.
#[cfg(all(test, target_os = "macos"))]
mod reading_tests {
    use std::collections::HashMap;

    use objc2::rc::autoreleasepool;
    use objc2::AnyThread;
    use objc2_app_kit::{
        NSBitmapImageFileType, NSBitmapImageRep, NSColor, NSDeviceRGBColorSpace, NSFont,
        NSFontAttributeName, NSGraphicsContext, NSRectFill, NSStringDrawing,
    };
    use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

    use super::*;

    /// Draws each text with its top left corner at a point, black on white.
    fn draw(width: usize, height: usize, size: f64, texts: &[(&str, f64, f64)]) -> Vec<u8> {
        autoreleasepool(|_| unsafe {
            let bitmap = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                width as isize,
                height as isize,
                8,
                4,
                true,
                false,
                NSDeviceRGBColorSpace,
                0,
                0,
            )
            .unwrap();
            let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap).unwrap();
            NSGraphicsContext::saveGraphicsState_class();
            NSGraphicsContext::setCurrentContext(Some(&context));
            NSColor::whiteColor().setFill();
            NSRectFill(NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(width as f64, height as f64),
            ));
            let font = NSFont::systemFontOfSize(size);
            let attributes = NSDictionary::from_slices(&[NSFontAttributeName], &[font.as_ref()]);
            for (text, x, y) in texts {
                let text = NSString::from_str(text);
                let drawn = text.sizeWithAttributes(Some(&attributes));
                let at = NSPoint::new(*x, height as f64 - y - drawn.height);
                text.drawAtPoint_withAttributes(at, Some(&attributes));
            }
            NSGraphicsContext::restoreGraphicsState_class();
            bitmap
                .representationUsingType_properties(
                    NSBitmapImageFileType::PNG,
                    &NSDictionary::new(),
                )
                .unwrap()
                .to_vec()
        })
    }

    const SAMPLES: [&str; 8] = [
        "El detector de texto debería ser más preciso",
        "const isDirty = computed(() => !isGif.value);",
        "La función recogió después cuántos años tenía",
        "Año 2026 Factura A-00192 total 1.234,56 €",
        "git commit --no-verify origin/develop",
        "Mañana iré a la reunión con el señor Núñez",
        "Settings are saved when you close the window",
        "https://github.com/foo/bar?id=42&page=7",
    ];

    /// Share of the words of a full screen of text that are read right.
    fn dense_screen(width: usize, height: usize, size: f64) -> f64 {
        let (column, line) = (size * 30.0, size * 1.8);
        let mut texts = Vec::new();
        for row in 0..((height as f64 - 20.0) / line) as usize {
            for col in 0..(width as f64 / column) as usize {
                let text = SAMPLES[texts.len() % SAMPLES.len()];
                texts.push((text, 10.0 + col as f64 * column, 10.0 + row as f64 * line));
            }
        }
        let png = draw(width, height, size, &texts);
        let started = std::time::Instant::now();
        let result = recognize_png(&png).unwrap();
        let took = started.elapsed();
        let mut found: HashMap<&str, usize> = HashMap::new();
        for word in result.text.split_whitespace() {
            *found.entry(word).or_default() += 1;
        }
        let wanted: Vec<&str> = texts.iter().flat_map(|t| t.0.split(' ')).collect();
        let right = wanted
            .iter()
            .filter(|word| match found.get_mut(**word) {
                Some(left) if *left > 0 => {
                    *left -= 1;
                    true
                }
                _ => false,
            })
            .count();
        let share = right as f64 / wanted.len() as f64;
        let read = result.text.split_whitespace().count();
        println!(
            "{width}x{height} at {size}: {share:.3}, {read} read of {}, {took:?}",
            wanted.len()
        );
        share
    }

    #[test]
    fn reads_a_dense_5k_screen() {
        // Without tiles Vision reads about 65% of it.
        assert!(dense_screen(5120, 2880, 22.0) >= 0.95);
    }

    #[test]
    fn reads_a_dense_retina_screen() {
        assert!(dense_screen(2880, 1800, 22.0) >= 0.95);
    }

    #[test]
    fn reads_a_small_capture_with_small_text() {
        let text = "La función recogió después cuántos años tenía";
        let png = draw(
            330,
            60,
            9.0,
            &[(text, 10.0, 8.0), ("Guardar como", 10.0, 32.0)],
        );
        let result = recognize_png(&png).unwrap();
        assert_eq!(
            result.text.replace("\n\n", "\n"),
            format!("{text}\nGuardar como")
        );
    }

    #[test]
    fn a_word_is_where_it_was_drawn() {
        let png = draw(
            3000,
            400,
            30.0,
            &[("hola", 100.0, 100.0), ("adiós", 2500.0, 100.0)],
        );
        let result = recognize_png(&png).unwrap();
        let words: Vec<&OcrWord> = result.lines.iter().flat_map(|line| &line.words).collect();
        assert_eq!(words.len(), 2);
        for (word, text, x) in [(words[0], "hola", 100.0), (words[1], "adiós", 2500.0)] {
            assert_eq!(word.text, text);
            assert!((word.x - x).abs() < 15.0, "{word:?}");
            assert!(
                (word.y + word.height / 2.0 - 118.0).abs() < 15.0,
                "{word:?}"
            );
        }
    }

    #[test]
    fn reads_a_long_address_across_two_tiles() {
        // Without an "l": some versions of macOS read it as "|", and this is about the seam.
        let address = "https://github.com/demo/repository/issues?q=open+state%3Abug&sort=updated&page=24&view=compact";
        let png = draw(
            2880,
            600,
            28.0,
            &[(address, 480.0, 200.0), ("Buscar aquí", 480.0, 300.0)],
        );
        let result = recognize_png(&png).unwrap();
        assert_eq!(
            result.text.replace("\n\n", "\n"),
            format!("{address}\nBuscar aquí")
        );
    }

    #[test]
    fn a_blank_image_has_no_text() {
        let result = recognize_png(&draw(200, 200, 12.0, &[])).unwrap();
        assert!(result.text.is_empty());
        assert!(result.lines.is_empty());
    }
}
