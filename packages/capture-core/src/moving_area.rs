//! Which part of a window scrolls.
//!
//! macOS says where a window is, not where the page starts inside it. The scroll itself
//! tells: the page moves as far as the scroll went, and nothing else does. The tabs and the
//! side panels stay, and what changes in them (a badge, a spinner, a minimap, the section
//! being read) does not go where the page goes.

use std::ops::Range;

use image::RgbaImage;

/// Difference in brightness that makes an edge, and under which two pixels are the same.
const EDGE: u8 = 12;
/// Difference between two papers, as those of a side panel and the page.
const PAPER: u8 = 3;
/// Part of the edges seen in a line that have to follow the scroll. Not most of them: what
/// goes under a bar, or comes from under it, cannot be followed, nor can a video.
const FOLLOWS: f32 = 0.3;
/// Edges that have to follow in a line. A few fit by chance.
const MIN_FOLLOWING: u32 = 3;
/// Comparisons in which a line has to follow nearly whole to be of the page, whatever it
/// does in the others.
const TRAVELS: u32 = 2;
/// Part of the comparisons in which a line that is not of the page changes, and how many
/// have to be made to say so.
const ALWAYS: f32 = 0.9;
const ENOUGH: u32 = 4;
/// Edges that stay in a line, on average, for it to be a bar or a panel.
const MIN_STAYING: f32 = 1.0;
/// What a line that does not follow takes from the page, next to what one that does adds.
/// Little, because cutting text is worse than keeping something that stays.
const PENALTY: f32 = 0.25;
/// Part of a line, and of the comparisons, in which two papers have to meet.
const MEET: f32 = 0.85;
/// Smallest area believed, as a part of each side.
const MIN_PART: f32 = 0.1;
/// Smallest scroll between two views worth comparing, as a part of the height.
const STEP: usize = 12;
/// The same for the first comparison, so a short scroll also says something.
const FIRST_STEP: usize = 50;
/// Parts of each side in which what is seen in a line is counted.
const PARTS: usize = 64;
/// Lines at each end of the page that do not say which columns it has.
const NEXT_TO_BAR: usize = 4;
/// Lines looked at to find where two papers meet: one in so many.
const SAMPLED: usize = 4;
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

/// What was seen in every line, a column or a row, part by part.
struct Lines {
    length: usize,
    /// Edges that went as far as the scroll.
    following: Vec<u32>,
    /// Edges that did not move at all.
    staying: Vec<u32>,
    /// Edges that came or went without following the scroll.
    changing: Vec<u32>,
    /// Comparisons in which most of the line followed. A side panel may scroll with the page
    /// for a while before it stays, and what was above it did too.
    travelled: Vec<u32>,
    /// Comparisons in which the line changed without following.
    restless: Vec<u32>,
    /// Sampled pixels where the paper is not the one of the line before.
    meeting: Vec<u32>,
    /// Pixels sampled in each part, of any line.
    sampled: [u32; PARTS],
}

impl Lines {
    fn new(length: usize) -> Self {
        Self {
            length,
            following: vec![0; length * PARTS],
            staying: vec![0; length * PARTS],
            changing: vec![0; length * PARTS],
            travelled: vec![0; length],
            restless: vec![0; length],
            meeting: vec![0; length * PARTS],
            sampled: [0; PARTS],
        }
    }

    /// The lines of the page, looking only at some `parts` of them. Up to `margin` empty
    /// lines are kept when nothing says where the page ends.
    fn page(&self, parts: Range<usize>, comparisons: u32, margin: usize) -> Option<Range<usize>> {
        let sum = |counts: &[u32]| {
            let mut sums = vec![0u32; self.length];
            for part in parts.clone() {
                let counts = &counts[part * self.length..][..self.length];
                sums.iter_mut()
                    .zip(counts)
                    .for_each(|(sum, count)| *sum += count);
            }
            sums
        };
        let (following, staying) = (sum(&self.following), sum(&self.staying));
        let (changing, meeting) = (sum(&self.changing), sum(&self.meeting));
        let follows = |line: usize| {
            if self.travelled[line] >= TRAVELS {
                return true;
            }
            let (moved, others) = (following[line], staying[line] + changing[line]);
            moved >= MIN_FOLLOWING && moved as f32 >= (moved + others) as f32 * FOLLOWS
        };
        let stays = |line: usize| {
            // What changes may be a video of the page, wider than its text. But that comes and
            // goes, and a minimap or a panel that plays is there all the time.
            let still = staying[line] * 2 >= changing[line]
                && staying[line] as f32 >= comparisons as f32 * MIN_STAYING;
            let restless =
                comparisons >= ENOUGH && self.restless[line] as f32 >= comparisons as f32 * ALWAYS;
            !follows(line) && (still || restless)
        };

        // The run of lines with most of the page, over what does not move inside it.
        let (mut best, mut most) = (None, 0.0);
        let (mut start, mut total) = (0, 0.0);
        for line in 0..self.length {
            if follows(line) {
                if total <= 0.0 {
                    (start, total) = (line, 0.0);
                }
                total += 1.0;
                if total > most {
                    (best, most) = (Some(start..line + 1), total);
                }
            } else if stays(line) {
                total -= PENALTY;
            }
        }
        let mut page = best?;

        // The margins say nothing. They go on until something that stays, or another paper.
        let sampled: u32 = self.sampled[parts.clone()].iter().sum();
        let meets = |line: usize| meeting[line] as f32 >= (sampled as f32 * MEET).max(1.0);
        let (mut start, mut end) = (page.start, page.end);
        while start > 0 && !meets(start) && !stays(start - 1) {
            start -= 1;
        }
        // The first row of the page is where its paper meets the bar, which is an edge.
        if start > 0 && !meets(start) && meets(start - 1) {
            start -= 1;
        }
        while end < self.length && !meets(end) && !stays(end) {
            end += 1;
        }
        // Without another paper to say where it ends, it is no more than this.
        if meets(start) || page.start - start <= margin {
            page.start = start;
        }
        if (end < self.length && meets(end)) || end - page.end <= margin {
            page.end = end;
        }
        Some(page)
    }
}

/// Compares views of a window as it scrolls.
pub struct MovingArea {
    width: usize,
    height: usize,
    /// Brightness of the last view compared.
    reference: Vec<u8>,
    position: isize,
    comparisons: u32,
    /// The rows of the page, as far as is known.
    page: Range<usize>,
    rows: Lines,
    columns: Lines,
}

impl MovingArea {
    pub fn new(first: RgbaImage, position: isize) -> Self {
        let (width, height) = (first.width() as usize, first.height() as usize);
        Self {
            width,
            height,
            reference: brightness(&first),
            position,
            comparisons: 0,
            page: 0..height,
            rows: Lines::new(height),
            columns: Lines::new(width),
        }
    }

    /// Looks at a frame that was placed at `position` of the page. `true` if it was far
    /// enough from the last one to say something.
    pub fn note(&mut self, frame: &RgbaImage, position: isize) -> bool {
        let (width, height) = (self.width, self.height);
        if (frame.width() as usize, frame.height() as usize) != (width, height) {
            return false;
        }
        let shift = position - self.position;
        let step = if self.comparisons == 0 {
            FIRST_STEP
        } else {
            STEP
        };
        if shift.unsigned_abs() < (height / step).max(1) {
            return false;
        }
        let next = brightness(frame);
        // Further than the view, nothing in it can be followed.
        if shift.unsigned_abs() < height * 3 / 4 {
            self.compare(&next, shift);
        }
        self.position = position;
        self.reference = next;
        true
    }

    fn compare(&mut self, next: &[u8], shift: isize) {
        let (width, height) = (self.width, self.height);
        let old = &self.reference;
        let two_rows = |view: &'_ [u8], row: usize| -> (Range<usize>, Range<usize>) {
            debug_assert!(row > 0 && (row + 1) * width <= view.len());
            (
                (row - 1) * width..row * width,
                row * width..(row + 1) * width,
            )
        };
        let inside = |row: isize| (1..height as isize).contains(&row).then_some(row as usize);
        let mut following = vec![0u8; width];
        let (mut staying, mut changing) = (following.clone(), following.clone());
        // The corners of the window and the scroll bar are not part of any row.
        let border = (width as f32 * BORDER) as usize;
        let mut went = vec![0u32; width];
        let (mut did_not, mut changed) = (went.clone(), went.clone());
        for row in 1..height {
            following.fill(0);
            staying.fill(0);
            changing.fill(0);
            let (above, here) = two_rows(next, row);
            let now = (&next[above.clone()], &next[here.clone()]);
            let before = (&old[above], &old[here]);
            // Where what is here now was, and where what was here is.
            for (from, view, seen, other) in [
                (row as isize + shift, &old[..], now, before),
                (row as isize - shift, next, before, now),
            ] {
                let Some(from) = inside(from) else { continue };
                let (above, here) = two_rows(view, from);
                let there = (&view[above], &view[here]);
                follow(
                    seen,
                    other,
                    there,
                    [&mut following, &mut staying, &mut changing],
                );
            }
            // Seen from the other view, it did follow.
            for (index, &went) in following.iter().enumerate() {
                staying[index] &= !went;
                changing[index] &= !went;
            }
            for column in 0..if self.page.contains(&row) { width } else { 0 } {
                went[column] += u32::from(following[column]);
                did_not[column] += u32::from(staying[column] | changing[column]);
                changed[column] += u32::from(changing[column]);
            }
            let part = row * PARTS / height * width;
            for (counts, seen) in [
                (&mut self.columns.following, &following),
                (&mut self.columns.staying, &staying),
                (&mut self.columns.changing, &changing),
            ] {
                let counts = counts[part..][..width].iter_mut();
                counts
                    .zip(seen)
                    .for_each(|(sum, &one)| *sum += u32::from(one));
            }
            for (counts, seen) in [
                (&mut self.rows.following, &following),
                (&mut self.rows.staying, &staying),
                (&mut self.rows.changing, &changing),
            ] {
                for part in 0..PARTS {
                    let from = (part * width).div_ceil(PARTS).max(border);
                    let to = ((part + 1) * width).div_ceil(PARTS).min(width - border);
                    let seen = seen.get(from..to).unwrap_or_default();
                    counts[part * height + row] +=
                        seen.iter().map(|&one| u32::from(one)).sum::<u32>();
                }
            }
        }
        for column in 0..width {
            let whole = went[column] >= MIN_FOLLOWING && went[column] > did_not[column];
            self.columns.travelled[column] += u32::from(whole);
            let restless = changed[column] >= MIN_FOLLOWING && changed[column] > went[column];
            self.columns.restless[column] += u32::from(restless);
        }
        self.comparisons += 1;
        self.find_papers(next);
        if let Some(area) = self.area() {
            self.page = area.top as usize..area.bottom as usize;
        }
    }

    fn find_papers(&mut self, view: &[u8]) {
        let (width, height) = (self.width, self.height);
        for row in (0..height).step_by(SAMPLED) {
            let pixels = &view[row * width..][..width];
            let part = row * PARTS / height;
            self.columns.sampled[part] += 1;
            let counts = &mut self.columns.meeting[part * width..][1..width];
            for (count, pair) in counts.iter_mut().zip(pixels.windows(2)) {
                *count += u32::from(pair[0].abs_diff(pair[1]) > PAPER);
            }
        }
        for column in (0..width).step_by(SAMPLED) {
            self.rows.sampled[column * PARTS / width] += 1;
        }
        for row in 1..height {
            for column in (0..width).step_by(SAMPLED) {
                let at = row * width + column;
                let meets = view[at].abs_diff(view[at - width]) > PAPER;
                self.rows.meeting[column * PARTS / width * height + row] += u32::from(meets);
            }
        }
    }

    /// The part that scrolls, with its margins. `None` when nothing moved, or too little.
    pub fn area(&self) -> Option<Area> {
        let (width, height) = (self.width, self.height);
        // The parts fully inside, or the one it is in.
        let parts = |lines: &Range<usize>, length: usize| {
            // Not the lines next to a bar, where its own border may be.
            let first = ((lines.start + NEXT_TO_BAR) * PARTS).div_ceil(length);
            let last = lines.end.saturating_sub(NEXT_TO_BAR) * PARTS / length;
            if first < last {
                first..last
            } else {
                let only = (lines.start * PARTS / length).min(PARTS - 1);
                only..only + 1
            }
        };
        // The margins beside a page are always empty. Every row has something sooner or later.
        let columns_in = |parts| self.columns.page(parts, self.comparisons, width);
        let blank = height / (2 * self.comparisons.max(1) as usize);
        let rows_in = |parts| self.rows.page(parts, self.comparisons, blank);
        // What is above the page also says something of its columns, so look again without it.
        let columns = columns_in(0..PARTS)?;
        let rows = rows_in(parts(&columns, width))?;
        let mut columns = columns_in(parts(&rows, height))?;
        let rows = rows_in(parts(&columns, width))?;
        if (columns.len() as f32) < width as f32 * MIN_PART
            || (rows.len() as f32) < height as f32 * MIN_PART
        {
            return None;
        }
        let border = (width as f32 * BORDER) as usize;
        if columns.start <= border {
            columns.start = 0;
        }
        if width - columns.end <= border {
            columns.end = width;
        }
        Some(Area {
            left: columns.start as u32,
            top: rows.start as u32,
            right: columns.end as u32,
            bottom: rows.end as u32,
        })
    }
}

/// Two rows of a view, one above the other.
type Pair<'a> = (&'a [u8], &'a [u8]);

/// Marks the edges of `seen` that are also in `there`, where the scroll takes them, and
/// those that are not: following, staying and changing. `other` is the same place in the other view: what is in both places,
/// as in a list with all its rows the same, says nothing.
fn follow(seen: Pair, other: Pair, there: Pair, marks: [&mut [u8]; 3]) {
    let [following, staying, changing] = marks;
    let width = following.len();
    let (seen, other, there) = (
        (&seen.0[..width], &seen.1[..width]),
        (&other.0[..width], &other.1[..width]),
        (&there.0[..width], &there.1[..width]),
    );
    let (staying, changing) = (&mut staying[..width], &mut changing[..width]);
    for x in 0..width {
        let same = |pair: Pair| {
            (seen.0[x].abs_diff(pair.0[x]) < EDGE) & (seen.1[x].abs_diff(pair.1[x]) < EDGE)
        };
        let edge = seen.0[x].abs_diff(seen.1[x]) >= EDGE;
        let (stayed, went) = (same(other), same(there));
        following[x] |= u8::from(edge & went & !stayed);
        staying[x] |= u8::from(edge & !went & stayed);
        changing[x] |= u8::from(edge & !went & !stayed);
    }
}

fn brightness(image: &RgbaImage) -> Vec<u8> {
    let pixels = image.as_raw().chunks_exact(4);
    pixels
        .map(|pixel| ((pixel[0] as u16 + 2 * pixel[1] as u16 + pixel[2] as u16) / 4) as u8)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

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
        // The panel has a rule beside it, so the margin does not reach the heading.
        let view = |top: u32| {
            let mut frame = browser(top, PANEL, 220);
            (BAR..400).for_each(|y| frame.put_pixel(120, y, Rgba([90, 90, 90, 255])));
            for y in (100..110).filter_map(|row| (row + BAR).checked_sub(top)) {
                if y >= BAR {
                    (90..110).for_each(|x| frame.put_pixel(x, y, Rgba([0, 0, 0, 255])));
                }
            }
            frame
        };
        let mut moving = MovingArea::new(view(0), 0);
        for step in 1..8 {
            moving.note(&view(step * 47), (step * 47) as isize);
        }
        assert_eq!(moving.area().map(|area| area.left), Some(PANEL));
    }

    /// Paints over a window what is not the page, in each step of the scroll.
    type Extra = fn(&mut RgbaImage, u32);

    fn fill(frame: &mut RgbaImage, columns: Range<u32>, rows: Range<u32>, shade: u8) {
        for (x, y) in columns.flat_map(|x| rows.clone().map(move |y| (x, y))) {
            frame.put_pixel(x, y, Rgba([shade, shade, shade, 255]));
        }
    }

    /// Text that is not the same in each `version`.
    fn write(frame: &mut RgbaImage, columns: Range<u32>, rows: Range<u32>, version: u32) {
        for (x, y) in columns.flat_map(|x| rows.clone().map(move |y| (x, y))) {
            let seed = (x << 20) ^ ((y - rows.start) << 8) ^ version;
            let mixed = (seed ^ (seed >> 15)).wrapping_mul(0x2c1b_3c6d);
            if (mixed ^ (mixed >> 13)) % 7 < 2 {
                frame.put_pixel(x, y, Rgba([40, 40, 40, 255]));
            }
        }
    }

    /// What real windows do beside the page while it scrolls. All of these were kept with
    /// it up to 0.13.2: any change made something part of the page.
    #[test]
    fn what_changes_without_scrolling_is_left_out() {
        let cases: [(&str, Extra, Area); 7] = [
            (
                "a badge in the panel",
                |frame, step| {
                    if step >= 3 {
                        fill(frame, 40..60, 200..214, 90);
                    }
                },
                area(PANEL, BAR, 500, 400),
            ),
            (
                "the section being read",
                |frame, step| {
                    fill(frame, 4..70, 80 + step * 20..96 + step * 20, 150);
                },
                area(PANEL, BAR, 500, 400),
            ),
            (
                "a tab that loads",
                |frame, step| {
                    write(frame, 210..400, 20..32, step);
                },
                area(PANEL, BAR, 500, 400),
            ),
            (
                "a line count at the bottom",
                |frame, step| {
                    fill(frame, 0..500, 376..400, 200);
                    write(frame, 100..300, 382..392, step);
                },
                area(PANEL, BAR, 500, 376),
            ),
            (
                "a video on the right",
                |frame, step| {
                    fill(frame, 400..500, BAR..400, 180);
                    write(frame, 402..500, 90..300, step);
                },
                area(PANEL, BAR, 400, 400),
            ),
            (
                "a small copy of the page, slower",
                |frame, step| {
                    fill(frame, 440..500, BAR..400, 225);
                    for line in 0..80 {
                        let y = (BAR + line * 5).saturating_sub(step * 4);
                        if (BAR..399).contains(&y) {
                            fill(frame, 444..450 + line * 7 % 40, y..y + 2, 80);
                        }
                    }
                },
                area(PANEL, BAR, 440, 400),
            ),
            (
                "a list that puts another on top",
                |frame, step| {
                    fill(frame, 0..PANEL, BAR..400, 240);
                    for line in 0..16 {
                        let y = BAR + 4 + line * 21;
                        write(frame, 6..70, y..y + 9, (line + 16 - step / 2) % 16);
                    }
                },
                area(PANEL, BAR, 500, 400),
            ),
        ];
        for (name, extra, expected) in cases {
            for up in [false, true] {
                let view = |step: u32| {
                    let top = if up { 500 - step * 47 } else { step * 47 };
                    let mut frame = browser(top, PANEL, 220);
                    extra(&mut frame, step);
                    (frame, top as isize)
                };
                let (first, at) = view(0);
                let mut moving = MovingArea::new(first, at);
                for step in 1..10 {
                    let (frame, at) = view(step);
                    assert!(moving.note(&frame, at));
                }
                assert_eq!(moving.area(), Some(expected), "{name}, up: {up}");
            }
        }
    }

    /// As the list of files in GitHub, which goes up with the page until it sticks.
    #[test]
    fn a_panel_that_moved_with_the_page_is_kept_whole() {
        let view = |step: u32| {
            let mut frame = browser(step * 47, PANEL, 220);
            fill(&mut frame, 0..PANEL, BAR..400, 240);
            for line in 0..20 {
                let y = BAR + 160 + line * 23 - (step * 47).min(141);
                write(&mut frame, 6..70, y.min(400)..(y + 9).min(400), line);
            }
            frame
        };
        let mut moving = MovingArea::new(view(0), 0);
        for step in 1..20 {
            moving.note(&view(step), (step * 47) as isize);
        }
        assert_eq!(moving.area(), Some(area(0, BAR, 500, 400)));
    }

    #[test]
    fn a_short_scroll_is_enough() {
        let mut moving = MovingArea::new(browser(0, PANEL, 220), 0);
        assert!(moving.note(&browser(12, PANEL, 220), 12));
        assert_eq!(moving.area(), Some(area(PANEL, BAR, 500, 400)));
    }

    #[test]
    fn a_video_in_the_page_is_part_of_it() {
        let view = |step: u32| {
            let mut frame = browser(step * 47, PANEL, 220);
            let shown = |row: u32| (row + BAR).saturating_sub(step * 47).clamp(BAR, 400);
            write(&mut frame, PANEL + 5..495, shown(150)..shown(270), step);
            frame
        };
        let mut moving = MovingArea::new(view(0), 0);
        for step in 1..12 {
            moving.note(&view(step), (step * 47) as isize);
        }
        assert_eq!(moving.area(), Some(area(PANEL, BAR, 500, 400)));
    }

    fn area(left: u32, top: u32, right: u32, bottom: u32) -> Area {
        Area {
            left,
            top,
            right,
            bottom,
        }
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
