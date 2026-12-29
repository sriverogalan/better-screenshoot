//! Which part of a window scrolls.
//!
//! macOS says where a window is, not where the page starts inside it. The scroll itself
//! tells: the page moves, and the tabs, the address bar and the side panels do not.

use std::collections::HashMap;

use image::{Rgba, RgbaImage};

/// Difference at which a channel of a pixel counts as changed.
const CHANGED: u8 = 12;
/// Difference under which two pixels are the same paper.
const SAME: u8 = 3;
/// Part of the comparisons in which a line of pixels has to change to be part of the page.
/// A title or a spinner in the bar changes now and then; the page, nearly always.
const USUAL: f32 = 0.34;
/// Pixels that have to change in a line. A blinking caret is not a page.
const MIN_PIXELS: u32 = 4;
/// Smallest area believed, as a part of each side.
const MIN_PART: f32 = 0.2;
/// Smallest scroll between two views worth comparing, as a part of the height.
const STEP: usize = 12;
/// Bands of rows in which the changes of each column are counted.
const BANDS: usize = 64;
/// A strip this thin at the side of a window is its border or the scroll bar, as a part
/// of the width.
const BORDER: f32 = 0.015;

/// Part of a frame, in pixels. `right` and `bottom` are outside of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl Area {
    pub fn width(&self) -> u32 {
        self.right - self.left
    }

    pub fn height(&self) -> u32 {
        self.bottom - self.top
    }
}

/// Compares views of a window as it scrolls.
pub struct MovingArea {
    reference: RgbaImage,
    position: isize,
    comparisons: u32,
    /// How many comparisons changed each row.
    rows: Vec<u32>,
    /// Pixels changed in each column, band by band.
    columns: Vec<u32>,
}

impl MovingArea {
    pub fn new(first: RgbaImage, position: isize) -> Self {
        Self {
            position,
            comparisons: 0,
            rows: vec![0; first.height() as usize],
            columns: vec![0; first.width() as usize * BANDS],
            reference: first,
        }
    }

    /// Looks at a frame that was placed at `position` of the page. `true` if it was far
    /// enough from the last one to say something.
    pub fn note(&mut self, frame: &RgbaImage, position: isize) -> bool {
        let far = position.abs_diff(self.position) >= frame.height() as usize / STEP;
        if !far || frame.dimensions() != self.reference.dimensions() {
            return false;
        }
        let (width, height) = (frame.width() as usize, frame.height() as usize);
        let stride = width * 4;
        let pairs = self
            .reference
            .as_raw()
            .chunks_exact(stride)
            .zip(frame.as_raw().chunks_exact(stride));
        for (row, ((before, after), count)) in pairs.zip(&mut self.rows).enumerate() {
            // Most rows of a bar are the same, and this says it at once.
            if before == after {
                continue;
            }
            let mut changed = 0;
            let band = &mut self.columns[row * BANDS / height * width..][..width];
            let pixels = before.chunks_exact(4).zip(after.chunks_exact(4));
            for ((before, after), column) in pixels.zip(band) {
                let differs = before
                    .iter()
                    .zip(after)
                    .any(|(a, b)| a.abs_diff(*b) >= CHANGED);
                changed += u32::from(differs);
                *column += u32::from(differs);
            }
            *count += u32::from(changed >= MIN_PIXELS);
        }
        self.comparisons += 1;
        self.position = position;
        self.reference = frame.clone();
        true
    }

    /// The part that scrolls, with its margins. `None` when nothing moved, or too little.
    pub fn area(&self) -> Option<Area> {
        let usual = (self.comparisons as f32 * USUAL).ceil().max(1.0) as u32;
        let extent = |counts: &[u32], least: u32| -> Option<(u32, u32)> {
            let first = counts.iter().position(|&count| count >= least)?;
            let last = counts.iter().rposition(|&count| count >= least)?;
            Some((first as u32, last as u32 + 1))
        };
        let (width, height) = self.reference.dimensions();
        let (top, bottom) = extent(&self.rows, usual)?;
        // Beside the page, and not in the bar above it, one change is enough: a column cut
        // by mistake is worse than a side panel that stays.
        let mut columns = vec![0u32; width as usize];
        let bands = (top as usize * BANDS).div_ceil(height as usize)
            ..(bottom as usize * BANDS / height as usize).min(BANDS);
        for band in bands {
            let counts = &self.columns[band * width as usize..][..width as usize];
            columns
                .iter_mut()
                .zip(counts)
                .for_each(|(sum, count)| *sum += count);
        }
        let (left, right) = extent(&columns, MIN_PIXELS)?;
        let mut area = Area {
            left,
            top,
            right,
            bottom,
        };
        if (area.width() as f32) < width as f32 * MIN_PART
            || (area.height() as f32) < height as f32 * MIN_PART
        {
            return None;
        }

        // The margins of a page do not change. They go on while the paper does.
        let view = &self.reference;
        let is_paper = |x: u32, y: u32, paper| same(view.get_pixel(x, y), paper);
        let rows = area.top..area.bottom;
        let column = |x: u32| rows.clone().map(move |y| *view.get_pixel(x, y));
        let paper = most_common(column(area.left));
        while area.left > 0 && rows.clone().all(|y| is_paper(area.left - 1, y, &paper)) {
            area.left -= 1;
        }
        let paper = most_common(column(area.right - 1));
        while area.right < width && rows.clone().all(|y| is_paper(area.right, y, &paper)) {
            area.right += 1;
        }
        let border = (width as f32 * BORDER) as u32;
        if area.left <= border {
            area.left = 0;
        }
        if width - area.right <= border {
            area.right = width;
        }
        let columns = area.left..area.right;
        let row = |y: u32| columns.clone().map(move |x| *view.get_pixel(x, y));
        let paper = most_common(row(area.top));
        while area.top > 0 && columns.clone().all(|x| is_paper(x, area.top - 1, &paper)) {
            area.top -= 1;
        }
        let paper = most_common(row(area.bottom - 1));
        while area.bottom < height && columns.clone().all(|x| is_paper(x, area.bottom, &paper)) {
            area.bottom += 1;
        }
        Some(area)
    }
}

fn most_common(pixels: impl Iterator<Item = Rgba<u8>>) -> Rgba<u8> {
    let mut counts = HashMap::new();
    for pixel in pixels {
        *counts.entry(pixel.0).or_insert(0u32) += 1;
    }
    let most = counts
        .into_iter()
        .max_by_key(|&(pixel, count)| (count, pixel));
    Rgba(most.map_or([0; 4], |(pixel, _)| pixel))
}

fn same(a: &Rgba<u8>, b: &Rgba<u8>) -> bool {
    a.0.iter().zip(b.0).all(|(a, b)| a.abs_diff(b) <= SAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: u32 = 60;
    const PANEL: u32 = 80;
    const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);

    /// A browser: a bar on top, maybe a side panel, and lines of text with margins.
    fn browser(top: u32, panel: u32, bar_shade: u8) -> RgbaImage {
        RgbaImage::from_fn(500, 400, |x, y| {
            let mark = |x: u32, y: u32| (x * 31 + y * 17 + x * y) % 5 < 2;
            let grey = |shade: u8| Rgba([shade, shade, shade, 255]);
            if y < BAR {
                let written = (20..32).contains(&y) && x < 200 && mark(x, y);
                return grey(if written { 40 } else { bar_shade });
            }
            if x < panel {
                return grey(if mark(x, y) && y % 20 < 8 { 60 } else { 240 });
            }
            let row = y - BAR + top;
            let inside = (panel + 50..460).contains(&x) && row >= 30;
            let ink = inside && row % 20 < 10 && mark(x + row / 20 * 7, row);
            if ink {
                grey(20)
            } else {
                WHITE
            }
        })
    }

    fn found(panel: u32) -> Option<Area> {
        let mut moving = MovingArea::new(browser(0, panel, 220), 0);
        for step in 1..8 {
            let mut frame = browser(step * 47, panel, 220);
            if step == 3 {
                // The page changed its title.
                for x in 210..260 {
                    frame.put_pixel(x, 25, Rgba([0, 0, 0, 255]));
                }
            }
            moving.note(&frame, (step * 47) as isize);
        }
        moving.area()
    }

    #[test]
    fn the_bar_of_a_browser_is_left_out_and_the_margins_stay() {
        let area = Area {
            left: 0,
            top: BAR,
            right: 500,
            bottom: 400,
        };
        assert_eq!(found(0), Some(area));
    }

    #[test]
    fn a_side_panel_is_left_out() {
        let area = Area {
            left: PANEL,
            top: BAR,
            right: 500,
            bottom: 400,
        };
        assert_eq!(found(PANEL), Some(area));
    }

    /// A heading further to the left than the rest, on screen only for a moment.
    #[test]
    fn what_goes_by_once_is_not_cut() {
        let mut first = browser(0, PANEL, 220);
        for (x, y) in (90..110).flat_map(|x| (70..80).map(move |y| (x, y))) {
            first.put_pixel(x, y, Rgba([0, 0, 0, 255]));
        }
        // The panel has a rule beside it, so the margin does not reach the heading.
        let ruled = |mut frame: RgbaImage| {
            (BAR..400).for_each(|y| frame.put_pixel(120, y, Rgba([90, 90, 90, 255])));
            frame
        };
        let mut moving = MovingArea::new(ruled(first), 0);
        for step in 1..8 {
            moving.note(&ruled(browser(step * 47, PANEL, 220)), (step * 47) as isize);
        }
        assert_eq!(moving.area().map(|area| area.left), Some(PANEL));
    }

    #[test]
    fn a_window_that_does_not_scroll_has_no_area() {
        let mut moving = MovingArea::new(browser(0, 0, 220), 0);
        assert!(!moving.note(&browser(0, 0, 180), 0));
        assert_eq!(moving.area(), None);
    }

    #[test]
    fn a_small_box_that_changes_is_not_the_page() {
        let mut moving = MovingArea::new(browser(0, 0, 220), 0);
        let mut frame = browser(0, 0, 220);
        for (x, y) in (200..240).flat_map(|x| (200..240).map(move |y| (x, y))) {
            frame.put_pixel(x, y, Rgba([200, 0, 0, 255]));
        }
        assert!(moving.note(&frame, 100));
        assert_eq!(moving.area(), None);
    }
}
