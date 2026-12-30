//! Scrolls synthetic pages under a fixed region and compares the stitched image with the
//! page itself, row by row.

use capture_core::{PushOutcome, ScrollStitcher};
use image::{Pixel, Rgba, RgbaImage};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const WIDTH: u32 = 640;
const VIEW: u32 = 420;
const PAGE: u32 = 3600;

fn hash(value: u32) -> u32 {
    let mut hash = value.wrapping_mul(2_654_435_761);
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(1_274_126_177);
    hash ^ (hash >> 16)
}

type Colour = [u8; 3];
const WHITE: Colour = [255, 255, 255];
const INK: Colour = [34, 34, 40];

/// A page drawn in points, `scale` pixels each.
struct Page {
    image: RgbaImage,
    scale: u32,
}

impl Page {
    fn new(width: u32, scale: u32, background: Colour) -> Self {
        let [r, g, b] = background;
        Self {
            image: RgbaImage::from_pixel(width * scale, PAGE * scale, Rgba([r, g, b, 255])),
            scale,
        }
    }

    fn rect(&mut self, x: u32, y: u32, width: u32, height: u32, [r, g, b]: Colour) {
        let s = self.scale;
        for y in y * s..((y + height) * s).min(self.image.height()) {
            for x in x * s..((x + width) * s).min(self.image.width()) {
                self.image.put_pixel(x, y, Rgba([r, g, b, 255]));
            }
        }
    }

    /// Letters as 5x7 blocks in a 7x14 cell. Not a font, but as different from each other.
    fn text(&mut self, x: u32, y: u32, text: &str, colour: Colour) {
        for (index, letter) in text.bytes().enumerate() {
            if letter == b' ' {
                continue;
            }
            for cell in 0..35u32 {
                if hash(letter as u32 * 64 + cell) % 100 < 45 {
                    let left = x + index as u32 * 7 + cell % 5;
                    self.rect(left, y + cell / 5 * 2, 1, 2, colour);
                }
            }
        }
    }
}

/// `hsl(hue, 70%, light)` as a browser paints it.
fn hsl(hue: u32, light: f32) -> Colour {
    let a = 0.7 * light.min(1.0 - light);
    let channel = |n: f32| {
        let k = (n + (hue % 360) as f32 / 30.0) % 12.0;
        let value = light - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (value * 255.0).round() as u8
    };
    [channel(0.0), channel(8.0), channel(4.0)]
}

fn words(seed: u32, count: u32) -> String {
    (0..count)
        .map(|word| {
            let length = 2 + hash(seed * 131 + word) % 8;
            (0..length)
                .map(|i| (b'a' + (hash(seed * 7919 + word * 97 + i) % 26) as u8) as char)
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Full-width rows of one colour each, with "Row 12" at the left.
fn flat_rows(width: u32, scale: u32, height: u32, colour: impl Fn(u32) -> Colour) -> Page {
    let mut page = Page::new(width, scale, WHITE);
    for row in 0..PAGE / height {
        page.rect(0, row * height, width, height, colour(row));
        let label = format!("Row {}", row + 1);
        page.text(16, row * height + height / 2 - 7, &label, INK);
    }
    page
}

fn page(name: &str, scale: u32) -> Page {
    const PALETTE: [Colour; 6] = [
        [254, 202, 202],
        [253, 230, 138],
        [187, 247, 208],
        [191, 219, 254],
        [221, 214, 254],
        [251, 207, 232],
    ];
    match name {
        "hue rows" => flat_rows(WIDTH, scale, 60, |row| hsl(row * 37, 0.8)),
        "tall hue rows" => flat_rows(WIDTH, scale, 120, |row| hsl(row * 37, 0.8)),
        "short hue rows" => flat_rows(WIDTH, scale, 32, |row| hsl(row * 23, 0.85)),
        "palette rows" => flat_rows(WIDTH, scale, 60, |row| PALETTE[row as usize % 6]),
        "three colours" => flat_rows(WIDTH, scale, 48, |row| PALETTE[row as usize % 3]),
        "zebra" => flat_rows(WIDTH, scale, 40, |row| [WHITE, [243, 244, 246]][row as usize % 2]),
        // Different to the eye, the same to a luminance profile.
        "equal luminance" => flat_rows(WIDTH, scale, 60, |row| {
            [[255, 180, 180], [173, 204, 180], [180, 196, 235]][row as usize % 3]
        }),
        "one colour" => flat_rows(WIDTH, scale, 60, |_| [240, 240, 245]),
        "wide rows" => flat_rows(1600, scale, 60, |row| hsl(row * 37, 0.8)),
        "wide palette" => flat_rows(1600, scale, 60, |row| PALETTE[row as usize % 6]),
        "wide zebra" => {
            flat_rows(1600, scale, 40, |row| [WHITE, [243, 244, 246]][row as usize % 2])
        }
        "list" => {
            let mut page = Page::new(WIDTH, scale, WHITE);
            for row in 0..PAGE / 44 {
                page.rect(0, row * 44 + 43, WIDTH, 1, [225, 225, 230]);
                page.rect(16, row * 44 + 12, 20, 20, [120, 140, 220]);
                page.text(48, row * 44 + 15, &format!("Item {}", row + 1), INK);
            }
            page
        }
        "cards" => {
            let mut page = Page::new(WIDTH, scale, [244, 244, 247]);
            for card in 0..PAGE / 140 * 2 {
                let (x, y) = (16 + card % 2 * 312, card / 2 * 140 + 16);
                page.rect(x, y, 296, 124, [220, 220, 226]);
                page.rect(x + 1, y + 1, 294, 122, WHITE);
                page.text(x + 16, y + 16, &format!("Card {}", card + 1), INK);
                page.text(x + 16, y + 44, &words(card * 2, 4), [90, 90, 100]);
                page.text(x + 16, y + 64, &words(card * 2 + 1, 3), [90, 90, 100]);
                page.rect(x + 16, y + 92, 72, 20, [60, 100, 230]);
            }
            page
        }
        "table" => {
            let mut page = Page::new(WIDTH, scale, WHITE);
            for row in 0..PAGE / 32 {
                if row % 2 == 1 {
                    page.rect(0, row * 32, WIDTH, 32, [246, 247, 249]);
                }
                page.text(12, row * 32 + 9, &format!("{}", 1000 + row), INK);
                page.text(120, row * 32 + 9, &words(hash(row) % 9, 1), INK);
                page.text(280, row * 32 + 9, ["Paid", "Open", "Late"][(hash(row) % 3) as usize], INK);
                page.text(420, row * 32 + 9, &format!("{}.00", hash(row) % 90 + 10), INK);
            }
            page
        }
        "code" => {
            let mut page = Page::new(WIDTH, scale, [30, 30, 36]);
            for line in 0..PAGE / 18 {
                if hash(line + 5) % 6 > 0 {
                    let indent = hash(line) % 4 * 14;
                    page.text(12, line * 18 + 2, &format!("{}", line + 1), [110, 110, 120]);
                    page.text(50 + indent, line * 18 + 2, &words(line, 1 + hash(line) % 5), [210, 210, 220]);
                }
            }
            page
        }
        "article" => {
            let mut page = Page::new(WIDTH, scale, WHITE);
            for line in (0..PAGE / 24).filter(|line| line % 7 != 6) {
                page.text(40, line * 24 + 5, &words(line, 9), INK);
            }
            page
        }
        _ => panic!("no page called {name}"),
    }
}

const PAGES: [&str; 16] = [
    "hue rows",
    "tall hue rows",
    "short hue rows",
    "palette rows",
    "three colours",
    "zebra",
    "equal luminance",
    "one colour",
    "wide rows",
    "wide palette",
    "wide zebra",
    "list",
    "cards",
    "table",
    "code",
    "article",
];

/// Scroll position at each frame, in points. "up, " and a motion is the same from the bottom.
fn motion(name: &str) -> Vec<u32> {
    if let Some(name) = name.strip_prefix("up, ") {
        let tops = motion(name);
        let bottom = *tops.iter().max().unwrap();
        return tops.iter().map(|top| bottom - top).collect();
    }
    let steps = |count: u32, step: &dyn Fn(u32) -> i32| {
        let mut at = 0i32;
        let mut tops = vec![0];
        for frame in 0..count {
            at = (at + step(frame)).max(0);
            tops.push(at as u32);
        }
        tops
    };
    let mut tops = match name {
        // 20 points every 60 ms, a frame every 90 ms.
        "wheel" => (0..70).map(|frame| frame * 90 / 60 * 20).collect(),
        "slow" => steps(90, &|frame| 1 + (hash(frame) % 9) as i32),
        "varying" => steps(40, &|frame| (hash(frame + 3) % 90) as i32),
        // A notch every 100 ms at 60 frames per second, eased as browsers do.
        "smooth wheel" => steps(130, &|frame| [14, 24, 21, 16, 11, 6][frame as usize % 6]),
        // A flick on the trackpad: up to 6000 points per second, then it glides.
        "flick" => steps(100, &|frame| (100.0 * 0.93f32.powi(frame as i32 % 50)) as i32),
        // Reading, with corrections up. Many frames move one or two points, or none.
        "crawl" => steps(150, &|frame| (hash(frame / 9) % 6) as i32 - 1),
        "fast" => steps(12, &|frame| 120 + (hash(frame) % 100) as i32),
        "down up down" => steps(80, &|frame| match frame {
            0..=24 => 24,
            25..=44 => -12,
            45..=48 => 0,
            _ => 31,
        }),
        _ => panic!("no motion called {name}"),
    };
    // The page is at rest when the user presses "Done".
    tops.extend([*tops.last().unwrap(); 2]);
    tops
}

const MOTIONS: [&str; 5] = ["wheel", "slow", "varying", "fast", "down up down"];
/// As the app sees them, 60 frames per second.
const SMOOTH: [&str; 3] = ["smooth wheel", "flick", "crawl"];

const UP: [&str; 5] = [
    "up, wheel",
    "up, slow",
    "up, varying",
    "up, fast",
    "up, down up down",
];
const SMOOTH_UP: [&str; 3] = ["up, smooth wheel", "up, flick", "up, crawl"];

const EFFECTS: [&str; 10] = [
    "plain",
    "antialiasing",
    "scroll bar",
    "scroller inside",
    "sticky header",
    "sticky footer",
    "header and footer",
    "late rows",
    "torn, old on top",
    "torn, new on top",
];

/// What real pages do while they scroll. Each of these lost frames or joined them wrong up to 0.12.
const LIVELY: [&str; 5] = ["video", "corner video", "lazy pictures", "fading in", "hiding header"];

/// Where the picture blocks of a lively page are, in points.
const BLOCKS: std::ops::Range<u32> = 1..8;
const BLOCK: (u32, u32) = (70, 220);
fn block_top(block: u32) -> u32 {
    block * 440 + 90
}

struct Scene {
    page: Arc<Page>,
    effect: &'static str,
    tops: Vec<u32>,
}

const HEADER: u32 = 48;
const FOOTER: u32 = 40;
const BAR: u32 = 10;

impl Scene {
    fn new(page: Arc<Page>, motion_name: &str, effect: &'static str) -> Self {
        Self {
            page,
            effect,
            tops: motion(motion_name),
        }
    }

    fn view(&self) -> u32 {
        VIEW * self.page.scale
    }

    fn sticky(&self, image: &mut RgbaImage) {
        let scale = self.page.scale;
        let bottom = image.height() - FOOTER * scale;
        let mut bar = |top: u32, height: u32, seed: u32| {
            for y in 0..height * scale {
                for x in 0..image.width() {
                    let ink = (10..20).contains(&(y / scale)) && hash(x / scale / 3 + seed) % 3 == 0;
                    let shade = if ink { 40 } else { 235 };
                    image.put_pixel(x, top + y, Rgba([shade, shade, shade, 255]));
                }
            }
        };
        if self.effect.contains("header") {
            bar(0, HEADER, 1);
        }
        if self.effect.contains("footer") {
            bar(bottom, FOOTER, 900);
        }
    }

    /// Frames since a row of the page came into view, if it is there or was.
    fn in_view_for(&self, row: u32, index: usize) -> Option<usize> {
        let first = (self.tops.iter()).position(|top| top + VIEW > row && *top < row + BLOCK.1)?;
        index.checked_sub(first)
    }

    /// The parts of a page that change while it scrolls.
    fn liven(&self, image: &mut RgbaImage, top: u32, index: usize) {
        let scale = self.page.scale;
        let view = image.height();
        let mut fill = |x: u32, y: i64, width: u32, height: u32, paint: &dyn Fn(u32, u32) -> Rgba<u8>| {
            for dy in 0..height * scale {
                let at = y * scale as i64 + dy as i64;
                if (0..view as i64).contains(&at) {
                    for dx in 0..width * scale {
                        image.put_pixel(x * scale + dx, at as u32, paint(dx / scale, dy / scale));
                    }
                }
            }
        };
        let picture = |block: u32, dx: u32, dy: u32| {
            let [r, g, b] = hsl(block * 77 + dx / 3 + dy, 0.3 + (dy / 9 % 5) as f32 * 0.1);
            Rgba([r, g, b, 255])
        };
        let playing = |dx: u32, dy: u32| {
            let shade = hash(dx / 16 * 71 + dy / 16 * 1_009 + index as u32 * 65_537) as u8;
            Rgba([shade, shade / 2, 255 - shade, 255])
        };
        let (width, height) = (500, BLOCK.1);
        match self.effect {
            // Most of the view, so few pieces are left that say how far it moved.
            "large video" => fill(20, 500 - top as i64, 600, 350, &playing),
            "corner video" => fill(420, (VIEW - 110) as i64, 200, 100, &playing),
            "hiding header" => {
                // It leaves with the first 48 points, as slowly as the page moves.
                let left = HEADER.saturating_sub(self.tops[..=index].iter().max().unwrap() / 2);
                fill(0, 0, WIDTH, left, &|dx, _| {
                    let shade = if hash(dx / 5) % 3 == 0 { 40 } else { 235 };
                    Rgba([shade, shade, shade, 255])
                });
            }
            "video" | "lazy pictures" | "fading in" => {
                for block in BLOCKS {
                    let y = block_top(block);
                    let seen = self.in_view_for(y, index).unwrap_or(0);
                    let at = y as i64 - top as i64;
                    match self.effect {
                        "video" if block % 3 == 1 => fill(BLOCK.0, at, width, height, &playing),
                        "video" => {}
                        "lazy pictures" => fill(BLOCK.0, at, width, height, &|dx, dy| match seen {
                            0..=6 => Rgba([238, 238, 238, 255]),
                            _ => picture(block, dx, dy),
                        }),
                        _ => fill(BLOCK.0, at, width, height, &|dx, dy| {
                            let shown = (seen as f32 / 15.0).min(1.0);
                            picture(block, dx, dy).map(|value| {
                                (255.0 + (value as f32 - 255.0) * shown).round() as u8
                            })
                        }),
                    }
                }
            }
            _ => {}
        }
    }

    /// Whether a point of the finished page can be anything: a video, or what was still
    /// arriving when the user pressed "Done".
    fn may_differ(&self, x: u32, y: u32) -> bool {
        let last = *self.tops.last().unwrap();
        let in_block = |block: u32| {
            (block_top(block)..block_top(block) + BLOCK.1).contains(&y)
                && (BLOCK.0..BLOCK.0 + 500).contains(&x)
        };
        match self.effect {
            "corner video" => y >= self.tops.iter().max().unwrap() + VIEW - 110 && x >= 420,
            "hiding header" => y < HEADER,
            "large video" => (500..850).contains(&y) && (20..620).contains(&x),
            "video" => BLOCKS.step_by(3).any(in_block),
            // Some go by before they are there.
            "lazy pictures" | "fading in" => {
                let step = self.tops.windows(2).map(|pair| pair[1].abs_diff(pair[0])).max();
                let in_view = (last..last + VIEW).contains(&y);
                // Going up, the capture starts over some that are still arriving.
                let first = self.tops[0];
                let at_first = first > 0 && (first..first + VIEW).contains(&y);
                (in_view || at_first || step > Some(30)) && BLOCKS.into_iter().any(in_block)
            }
            _ => false,
        }
    }

    fn frame(&self, index: usize) -> RgbaImage {
        let scale = self.page.scale;
        let (page, view) = (&self.page.image, self.view());
        let top = self.tops[index] * scale;
        let before = self.tops[index.saturating_sub(1)] * scale;
        let seed = index as u32;

        let mut image =
            image::imageops::crop_imm(page, 0, top, page.width(), view).to_image();
        // Captured halfway through a scroll. Nothing handles these; only `matrix` has them.
        if self.effect.starts_with("torn") && index % 5 == 3 && index + 2 < self.tops.len() {
            let tear = view / 8 + hash(seed) % (view * 3 / 4);
            let (from, rows) = match self.effect {
                "torn, old on top" => (0, tear),
                _ => (tear, view - tear),
            };
            let old = image::imageops::crop_imm(page, 0, before + from, page.width(), rows);
            image::imageops::replace(&mut image, &old.to_image(), 0, from as i64);
        }

        match self.effect {
            "antialiasing" => {
                let paper = page.get_pixel(0, 0)[0];
                for (x, y, pixel) in image.enumerate_pixels_mut() {
                    // Only glyphs are drawn again, a few levels off each time.
                    if pixel[0] < 120 && pixel[0] != paper {
                        let off = (hash(x * 7 + (y + top) * 4099 + seed * 65_537) % 25) as u8;
                        *pixel = Rgba([pixel[0] + off, pixel[1] + off, pixel[2] + off, 255]);
                    }
                }
            }
            // The region is wider than what scrolls, so the bar is not at its edge.
            "scroll bar" | "scroller inside" => {
                let right = match self.effect {
                    "scroll bar" => image.width(),
                    _ => image.width() * 3 / 4,
                };
                let from = top * view / page.height();
                for y in from..from + 60 * scale {
                    for x in right - 8 * scale..right - 2 * scale {
                        image.put_pixel(x, y, Rgba([130, 130, 130, 255]));
                    }
                }
            }
            // The rows that just came in are still blank every fourth frame.
            "late rows" if index % 4 == 2 && top != before => {
                let blank = top.abs_diff(before).max(view / 6).min(view);
                let from = if top > before { view - blank } else { 0 };
                for y in from..from + blank {
                    for x in 0..image.width() {
                        image.put_pixel(x, y, Rgba([255, 255, 255, 255]));
                    }
                }
            }
            _ => {}
        }
        self.liven(&mut image, self.tops[index], index);
        self.sticky(&mut image);
        image
    }

    /// The whole page once everything on it is there.
    fn finished(&self, image: &mut RgbaImage) {
        if matches!(self.effect, "lazy pictures" | "fading in") {
            self.liven(image, 0, self.tops.len() + 1000);
        }
    }

    fn expected(&self) -> RgbaImage {
        let height = self.tops.iter().max().unwrap() * self.page.scale + self.view();
        let mut image =
            image::imageops::crop_imm(&self.page.image, 0, 0, self.page.image.width(), height)
                .to_image();
        self.finished(&mut image);
        self.sticky(&mut image);
        image
    }

    /// `Err` says what is wrong with the result.
    fn check(&self) -> Result<(), String> {
        let mut stitcher = ScrollStitcher::new(self.frame(0));
        let (mut misses, mut most) = (0, 0);
        let (mut over, mut under) = (0, 0);
        let start = self.tops[0] as isize * self.page.scale as isize;
        let mut at = start as i64;
        for index in 1..self.tops.len() {
            match stitcher.push(&self.frame(index)) {
                PushOutcome::NoOverlap => misses += 1,
                PushOutcome::Appended(shift) => {
                    misses = 0;
                    let real = self.tops[index] as i64 * self.page.scale as i64 - at;
                    over += u32::from(shift as i64 > real.abs());
                    under += u32::from((shift as i64) < real.abs());
                    at += real;
                }
                _ => misses = 0,
            }
            most = misses.max(most);
            let real = self.tops[index] as isize * self.page.scale as isize - start;
            // A frame that was not placed leaves the position where it was.
            if misses == 0 && stitcher.position() != real && std::env::var("TRACE").is_ok() {
                println!("{index}: at {} instead of {real}", stitcher.position());
            }
        }
        let (result, expected) = (stitcher.into_image(), self.expected());
        let stride = result.width() as usize * 4;
        let compared = match self.effect {
            "scroller inside" => stride * 3 / 4 - (BAR * self.page.scale) as usize * 4,
            _ => stride - (BAR * self.page.scale) as usize * 4,
        };
        let tolerance = if self.effect == "antialiasing" { 26 } else { 0 };
        let wrong = result
            .as_raw()
            .chunks_exact(stride)
            .zip(expected.as_raw().chunks_exact(stride))
            .enumerate()
            .position(|(row, (a, b))| {
                a[..compared]
                    .iter()
                    .zip(&b[..compared])
                    .enumerate()
                    .any(|(at, (a, b))| {
                        a.abs_diff(*b) > tolerance
                            && !self.may_differ(
                                at as u32 / 4 / self.page.scale,
                                row as u32 / self.page.scale,
                            )
                    })
            });
        let heights = result.height() as i64 - expected.height() as i64;
        if wrong.is_none() && heights == 0 && most <= 2 {
            return Ok(());
        }
        Err(format!(
            "wrong from {wrong:?}, {heights:+} rows, {over} moves too long, {under} too short, lost {most}"
        ))
    }
}

/// Every combination, a few at a time. Returns what failed.
fn failures(
    pages: &[&'static str],
    motions: &[&'static str],
    effects: &[&'static str],
) -> Vec<String> {
    let mut scenes = Vec::new();
    for scale in [1, 2] {
        for &name in pages {
            let page = Arc::new(page(name, scale));
            for &effect in effects {
                scenes.extend(motions.iter().map(|&motion| (effect, page.clone(), name, motion)));
            }
        }
    }
    let next = AtomicUsize::new(0);
    let failed = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..5 {
            scope.spawn(|| {
                while let Some((effect, page, name, motion)) =
                    scenes.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    if let Err(error) = Scene::new(page.clone(), motion, effect).check() {
                        failed.lock().unwrap().push(format!(
                            "{effect:18}|{}x|{name:16}|{motion:13}| {error}",
                            page.scale
                        ));
                    }
                }
            });
        }
    });
    let mut failed = failed.into_inner().unwrap();
    failed.sort();
    failed
}

fn assert_exact(pages: &[&'static str], motions: &[&'static str], effects: &[&'static str]) {
    let failed = failures(pages, motions, effects);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn flat_rows_with_short_labels_join_exactly() {
    assert_exact(&PAGES[..11], &["wheel"], &["plain", "scroll bar", "header and footer"]);
}

#[test]
fn any_page_joins_exactly_at_any_speed_down() {
    assert_exact(&PAGES, &["slow", "varying", "fast"], &["plain"]);
}

#[test]
fn text_drawn_a_little_differently_joins_exactly() {
    assert_exact(&PAGES, &["wheel"], &["antialiasing"]);
}

const TEXT_PAGES: [&str; 4] = ["article", "code", "cards", "table"];

/// The pages that lost most of their frames in 0.12.0, or were joined wrong.
#[test]
fn pages_that_change_while_they_scroll_join_exactly() {
    assert_exact(&TEXT_PAGES, &SMOOTH, &LIVELY);
}

#[test]
fn a_video_that_fills_the_view_does_not_lose_the_page() {
    assert_exact(&["article", "code"], &["smooth wheel", "crawl"], &["large video"]);
}

#[test]
fn any_page_joins_exactly_at_the_speed_of_a_hand() {
    assert_exact(&PAGES, &SMOOTH, &["plain"]);
}

#[test]
fn sticky_bars_and_late_rows_join_exactly_at_the_speed_of_a_hand() {
    assert_exact(&TEXT_PAGES, &SMOOTH, &["header and footer", "late rows", "scroller inside"]);
}

/// A real screen adds a little noise to flat colours. Taken from a live capture of 0.10.0.
#[test]
fn flat_bands_with_nothing_else_join_exactly() {
    let band = |row: u32| hsl(row / 60 % 12 * 30, 0.8);
    let frame = |top: u32, noise: u32| {
        RgbaImage::from_fn(300, 500, |x, y| {
            let shake = |channel: u32| (hash(noise * 7_919 + y * 911 + x * 3 + channel) % 3) as u8;
            let [r, g, b] = band(top + y);
            Rgba([r - shake(0), g - shake(1), b - shake(2), 255])
        })
    };
    for steps in [&[20, 40][..], &[40, 20, 20], &[7, 33, 90]] {
        let mut top = 38;
        let mut stitcher = ScrollStitcher::new(frame(top, 0));
        for (index, step) in steps.iter().cycle().take(24).enumerate() {
            top += step;
            let outcome = stitcher.push(&frame(top, index as u32 + 1));
            assert_eq!(outcome, PushOutcome::Appended(*step as usize), "frame {index}");
        }
    }
}

#[test]
fn a_jump_past_the_view_is_reported() {
    for name in ["code", "article", "hue rows"] {
        let page = page(name, 2);
        let view = |top| image::imageops::crop_imm(&page.image, 0, top, WIDTH * 2, 840).to_image();
        for jump in [900, 1100, 1440, 1730] {
            let mut stitcher = ScrollStitcher::new(view(0));
            assert_eq!(stitcher.push(&view(jump)), PushOutcome::NoOverlap, "{name} by {jump}");
        }
    }
}

#[test]
fn a_scroll_bar_inside_the_region_does_not_break_the_joins() {
    let pages = ["palette rows", "zebra", "list", "cards", "table"];
    assert_exact(&pages, &["wheel"], &["scroller inside"]);
}

#[test]
fn rows_painted_late_join_exactly() {
    assert_exact(&PAGES, &["wheel"], &["late rows"]);
}

#[test]
fn scrolling_back_up_adds_nothing() {
    assert_exact(&PAGES, &["down up down"], &["plain"]);
}

#[test]
fn any_page_joins_exactly_from_the_bottom_up() {
    assert_exact(&PAGES, &UP, &["plain"]);
}

#[test]
fn any_page_joins_exactly_up_at_the_speed_of_a_hand() {
    assert_exact(&PAGES, &SMOOTH_UP, &["plain"]);
}

#[test]
fn pages_that_change_join_exactly_from_the_bottom_up() {
    let effects = ["video", "corner video", "lazy pictures", "fading in"];
    assert_exact(&TEXT_PAGES, &SMOOTH_UP, &effects);
}

#[test]
fn bars_and_late_rows_join_exactly_from_the_bottom_up() {
    assert_exact(&TEXT_PAGES, &SMOOTH_UP, &["header and footer", "late rows", "scroller inside"]);
}

#[test]
fn flat_rows_with_a_scroll_bar_join_exactly_from_the_bottom_up() {
    assert_exact(&PAGES[..11], &["up, wheel"], &["scroll bar", "header and footer"]);
}

/// Every combination, to see what still fails. `EFFECT=late` runs only the effects with
/// that in their name.
#[test]
#[ignore = "a report, not a check"]
fn matrix() {
    let only = std::env::var("EFFECT").unwrap_or_default();
    let effects: Vec<_> = EFFECTS.into_iter().filter(|name| name.contains(&only)).collect();
    println!("{}", failures(&PAGES, &MOTIONS, &effects).join("\n"));
    println!("{}", failures(&PAGES, &UP, &effects).join("\n"));
}

#[test]
#[ignore = "a report, not a check"]
fn smooth_matrix() {
    let only = std::env::var("EFFECT").unwrap_or_default();
    let effects: Vec<_> = EFFECTS.into_iter().filter(|name| name.contains(&only)).collect();
    println!("{}", failures(&PAGES, &SMOOTH, &effects).join("\n"));
    println!("{}", failures(&PAGES, &SMOOTH_UP, &effects).join("\n"));
}

/// Jumps with nothing in common that are taken for a move.
#[test]
#[ignore = "a report, not a check"]
fn jumps() {
    for name in ["code", "article", "hue rows", "list", "cards", "table"] {
        let page = page(name, 1);
        let view = |top| image::imageops::crop_imm(&page.image, 0, top, WIDTH, VIEW).to_image();
        let (mut tried, mut wrong) = (0, Vec::new());
        for from in (0..1200).step_by(171) {
            for jump in (VIEW + 5..PAGE - VIEW - from).step_by(37) {
                let mut stitcher = ScrollStitcher::new(view(from));
                tried += 1;
                if stitcher.push(&view(from + jump)) != PushOutcome::NoOverlap {
                    wrong.push((from, jump, stitcher.position()));
                }
            }
        }
        println!("{name:9} {}/{tried} {:?}", wrong.len(), &wrong[..wrong.len().min(8)]);
    }
}

/// Run with `--release --nocapture`. Frames come every 90 ms.
#[test]
#[ignore = "a report, not a check"]
fn timing() {
    let wide = |name: &str| {
        let mut page = Page::new(1500, 2, WHITE);
        for line in 0..PAGE / 20 {
            match name {
                "dense text" => page.text(10, line * 20 + 3, &words(line, 30), INK),
                "flat rows" => {
                    page.rect(0, line * 20, 1500, 20, hsl(line / 3 * 37, 0.8));
                    if line % 3 == 1 {
                        page.text(16, line * 20 + 3, &format!("Row {}", line / 3), INK);
                    }
                }
                _ => page.text(10, line * 20 + 3, "the same line", INK),
            }
        }
        page.image
    };
    for name in ["dense text", "flat rows", "repeated"] {
        let page = wide(name);
        let frame = |top| image::imageops::crop_imm(&page, 0, top, 3000, 2000).to_image();
        for (case, top) in [("small step", 1060), ("long step", 2600), ("up", 700), ("no match", 4500)] {
            let (first, next) = (frame(1000), frame(top));
            let mut times = [0; 7].map(|_| {
                let mut stitcher = ScrollStitcher::new(first.clone());
                let started = Instant::now();
                std::hint::black_box(stitcher.push(&next));
                started.elapsed().as_secs_f64() * 1000.0
            });
            times.sort_by(f64::total_cmp);
            println!("{name:11} {case:11} median {:5.1} ms, worst {:5.1} ms", times[3], times[6]);
        }
    }
}
