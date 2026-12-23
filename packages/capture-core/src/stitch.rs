//! Stitches frames of a scrolling region into one tall image.
//!
//! Frames come from a user scrolling by hand, so the distance between two frames is
//! unknown and real pages are messy: blank bands, repeated rows, sticky headers and
//! footers, a scroll bar that fades in, a blinking caret. Each new frame is compared with
//! the last *accepted* frame to find how many rows the content moved up:
//!
//! * Rows that did not change between both frames at the same position (a sticky header,
//!   a sticky footer, blank margins) are left out of the comparison.
//! * Only rows with detail are scored. Blank rows match everywhere, so they prove nothing.
//! * Columns that never changed (a fixed sidebar) are ignored, and so is the right edge,
//!   where the scroll bar is.
//! * Choosing a move takes every column and row left. On flat rows with a short label, a few
//!   columns and the edges between rows are all that tells one move from another. Only to
//!   decide whether the chosen move is good enough are the few worst columns dropped.
//! * Browsers show blank bands while they catch up with a scroll. A band that was blank
//!   does not count against a match, and the rows painted later replace it.

use image::{Rgba, RgbaImage};

/// Columns in a row signature. Enough to tell body text apart without being exact.
const COLUMNS: usize = 64;
/// Mean difference (0..=255) under which two values are the same content.
const TOLERANCE: f32 = 3.0;
/// The same for a frame that did not move at all.
const IN_PLACE: f32 = 0.5;
/// Difference at which a row counts as changed between two frames.
const CHANGED: f32 = 1.5;
/// Contrast a row needs, against itself or its neighbour, to be used as evidence.
const DETAIL: f32 = 2.0;
/// Detailed rows needed before a match is believed.
const MIN_EVIDENCE: usize = 6;
/// Detailed rows scored to accept a move. More than this only costs time.
const MAX_SAMPLES: usize = 160;
/// Share of the worst columns ignored per row (scroll bars, carets, small animations) when
/// deciding whether the best move is good enough.
const TRIMMED: f32 = 0.12;
/// Columns at the right edge, where the scroll bar is, that are not compared.
const EDGE: usize = 3;
/// Difference added to every move, shared by the rows compared. A few rows that match by
/// chance must not beat many that match almost exactly.
const DOUBT: f32 = 5.0;
/// Share of the error of staying put under which a move is believed instead.
const STILL: f32 = 0.6;
/// Share of the error of the best move down under which a move up is believed instead.
const UP: f32 = 0.5;
/// Most that one column of a row counts against a move. A scroll bar in the middle of the
/// region differs a lot in one column; a wrong label, less but in more rows.
const CAP: f32 = 32.0;
/// Share of the frame a blank run must cover to be taken for content not painted yet.
const UNPAINTED: usize = 8;
/// Tallest image produced, in pixels. Past this, editors and browsers stop coping.
pub const MAX_STITCHED_HEIGHT: u32 = 30_000;

type Signature = [f32; COLUMNS];

/// What happened to the frame handed to [`ScrollStitcher::push`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushOutcome {
    /// Rows were appended; the value is how many rows the content moved.
    Appended(usize),
    /// The frame adds nothing new (the page did not scroll, or scrolled back up).
    Duplicate,
    /// The frame shares no usable overlap with the last one: it scrolled too far at once.
    NoOverlap,
    /// The image reached [`MAX_STITCHED_HEIGHT`].
    Full,
}

/// Incrementally builds a tall image out of overlapping frames.
pub struct ScrollStitcher {
    width: u32,
    frame_height: usize,
    /// Committed rows, RGBA.
    pixels: Vec<u8>,
    last: RgbaImage,
    last_signatures: Vec<Signature>,
    /// Row of `last` up to which its content is already in `pixels`.
    committed: usize,
    advanced: bool,
}

impl ScrollStitcher {
    pub fn new(first: RgbaImage) -> Self {
        Self {
            width: first.width(),
            frame_height: first.height() as usize,
            pixels: first.as_raw().clone(),
            last_signatures: signatures(&first),
            committed: first.height() as usize,
            last: first,
            advanced: false,
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height the finished image would have right now.
    pub fn height(&self) -> u32 {
        (self.rows() + self.frame_height - self.committed) as u32
    }

    /// Whether at least one scroll step was stitched.
    pub fn has_scrolled(&self) -> bool {
        self.advanced
    }

    fn rows(&self) -> usize {
        self.pixels.len() / self.stride()
    }

    fn stride(&self) -> usize {
        self.width as usize * 4
    }

    /// Appends the new rows of `frame`, if it overlaps the last accepted frame.
    pub fn push(&mut self, frame: &RgbaImage) -> PushOutcome {
        if frame.width() != self.width || frame.height() as usize != self.frame_height {
            return PushOutcome::NoOverlap;
        }
        if frame.as_raw() == self.last.as_raw() {
            return PushOutcome::Duplicate;
        }

        let next = signatures(frame);
        let shift = match find_shift(&self.last_signatures, &next) {
            Shift::Down(rows) => rows,
            Shift::None => return PushOutcome::Duplicate,
            Shift::Repainted => {
                self.repaint(frame, &next, 0, self.committed);
                self.last = frame.clone();
                self.last_signatures = next;
                return PushOutcome::Duplicate;
            }
            Shift::Unknown if !self.advanced && never_shown(&self.last_signatures, &next) => {
                *self = Self::new(frame.clone());
                return PushOutcome::Duplicate;
            }
            Shift::Unknown => return PushOutcome::NoOverlap,
        };
        if self.height() as usize + shift > MAX_STITCHED_HEIGHT as usize {
            return PushOutcome::Full;
        }

        let height = self.frame_height;
        let footer = static_rows(
            self.last_signatures.iter().rev().zip(next.iter().rev()),
            height / 2,
        );

        // A sticky footer was committed along with the content above it; take it back out.
        // It is added once, at the bottom, when the image is finished.
        let content_end = height - footer;
        if self.committed > content_end {
            let extra = (self.committed - content_end) * self.stride();
            self.pixels.truncate(self.pixels.len() - extra);
            self.committed = content_end;
        }

        self.repaint(frame, &next, shift, self.committed);

        // `committed` in the old frame is `committed - shift` in the new one.
        let from = self.committed.saturating_sub(shift);
        let stride = self.stride();
        self.pixels
            .extend_from_slice(&frame.as_raw()[from * stride..content_end * stride]);

        self.committed = content_end;
        self.last = frame.clone();
        self.last_signatures = next;
        self.advanced = true;
        PushOutcome::Appended(shift)
    }

    /// Replaces rows committed while they were blank with what `frame` shows there now.
    fn repaint(&mut self, frame: &RgbaImage, next: &[Signature], shift: usize, committed: usize) {
        let stride = self.stride();
        let first = self.rows() - committed;
        let blank = unpainted_rows(&self.last_signatures);
        let header = static_rows(self.last_signatures.iter().zip(next), next.len());
        for (row, blank) in blank.iter().enumerate().take(committed).skip(header + shift) {
            if *blank {
                let from = (row - shift) * stride;
                self.pixels[(first + row) * stride..][..stride]
                    .copy_from_slice(&frame.as_raw()[from..from + stride]);
            }
        }
    }

    /// The finished image, including the bottom of the last frame.
    pub fn into_image(mut self) -> RgbaImage {
        let start = self.committed * self.stride();
        self.pixels.extend_from_slice(&self.last.as_raw()[start..]);
        let height = (self.pixels.len() / self.stride()) as u32;
        RgbaImage::from_raw(self.width, height, self.pixels)
            .expect("rows are always appended whole")
    }
}

enum Shift {
    Down(usize),
    None,
    /// Nothing moved, but a band that was blank has its content now.
    Repainted,
    Unknown,
}

/// Leading rows that did not change between both frames, up to `limit`.
fn static_rows<'a>(
    pairs: impl Iterator<Item = (&'a Signature, &'a Signature)>,
    limit: usize,
) -> usize {
    pairs
        .take(limit)
        .take_while(|(a, b)| max_difference(a, b) < CHANGED)
        .count()
}

fn max_difference(a: &Signature, b: &Signature) -> f32 {
    a.iter()
        .zip(b)
        .map(|(left, right)| (left - right).abs())
        .fold(0.0, f32::max)
}

/// How many rows the content moved up between `old` and `new`.
fn find_shift(old: &[Signature], new: &[Signature]) -> Shift {
    let height = new.len();
    let columns: Vec<usize> = (0..COLUMNS)
        .filter(|&column| {
            old.iter()
                .zip(new)
                .any(|(a, b)| (a[column] - b[column]).abs() >= CHANGED)
        })
        .collect();
    if columns.is_empty() {
        return Shift::None;
    }

    let top = static_rows(old.iter().zip(new), height);
    let bottom = height - static_rows(old.iter().rev().zip(new.iter().rev()), height - top);

    // A caret, a spinner or a hover state changes a sliver of the region. A scroll does not.
    if bottom.saturating_sub(top) < height / 8 {
        return Shift::None;
    }

    let detailed: Vec<usize> = (top..bottom)
        .filter(|&row| has_detail(new, row, &columns))
        .collect();
    if detailed.len() < MIN_EVIDENCE {
        return Shift::Unknown;
    }
    let detailed = with_row_above(&detailed, top);

    let unpainted = unpainted_rows(old);
    // Nothing moved and only blank rows changed. The rows that stayed are the proof.
    let every: Vec<usize> = (0..COLUMNS).collect();
    let mut anchors = 0;
    let in_place = (0..height).all(|row| {
        if unpainted[row] {
            return true;
        }
        anchors += usize::from(has_detail(new, row, &every));
        max_difference(&old[row], &new[row]) < CHANGED
    });
    if in_place && anchors >= MIN_EVIDENCE {
        return Shift::Repainted;
    }

    let columns = match columns.partition_point(|&column| column < COLUMNS - EDGE) {
        0 => columns,
        inner => columns[..inner].to_vec(),
    };
    let mut keep = columns.len() - (columns.len() as f32 * TRIMMED) as usize;
    keep = keep.max(1);

    // A blank band at the bottom is where rows are painted last: it says nothing yet.
    let mut pending = vec![false; height];
    for row in (0..height).rev().take_while(|&row| unpainted[row]) {
        pending[row] = true;
    }
    match best_shift(old, new, &detailed, &pending, top, bottom, &columns, keep) {
        None if unpainted.contains(&true) => {
            best_shift(old, new, &detailed, &unpainted, top, bottom, &columns, keep)
        }
        found => found,
    }
    .map_or(Shift::Unknown, |shift| match shift {
        0 => Shift::None,
        rows => Shift::Down(rows),
    })
}

/// The move that explains `new` best, if any explains it well; 0 is staying put. Rows of
/// `old` marked in `skipped` are not compared. A move back up adds nothing, so it is 0 too.
#[allow(clippy::too_many_arguments)]
fn best_shift(
    old: &[Signature],
    new: &[Signature],
    detailed: &[usize],
    skipped: &[bool],
    top: usize,
    bottom: usize,
    columns: &[usize],
    keep: usize,
) -> Option<usize> {
    let (narrow_old, narrow_new) = (only(old, columns), only(new, columns));
    let shared = |shift: usize| -> Vec<usize> {
        detailed
            .iter()
            .copied()
            .filter(|row| row + shift >= bottom || !skipped[row + shift])
            .collect()
    };
    // Staying put must be beaten clearly: something that plays in place is not a scroll.
    let still = total_error(&narrow_old, &narrow_new, 0, &shared(0), bottom, f32::MAX);
    let doubt = DOUBT / shared(0).len() as f32;
    let mut best = still.map(|error| (0, doubt + (error - doubt) * STILL));
    for shift in 1..bottom.saturating_sub(top) {
        // On repeated content the shortest move that fits wins: it shares the most rows.
        let most = best.map_or(f32::MAX, |(_, error)| error);
        let rows = shared(shift);
        if let Some(error) = total_error(&narrow_old, &narrow_new, shift, &rows, bottom, most) {
            best = Some((shift, error));
        }
    }

    // On repeated rows a move up also looks like some move down. Equally good, down wins.
    let down = best.map_or(f32::MAX, |(_, error)| error);
    let shown: Vec<usize> = (top..bottom)
        .filter(|&row| !skipped[row] && has_detail(old, row, columns))
        .collect();
    let shown = with_row_above(&shown, top);
    // Up by nearly a whole view leaves too few rows to tell it from a jump.
    let up = (1..(bottom - top) * 3 / 4).any(|shift| {
        total_error(&narrow_new, &narrow_old, shift, &shown, bottom, down * UP).is_some()
            && score(new, old, shift, &shown, bottom, columns, keep)
                .is_some_and(|error| error <= TOLERANCE)
    });
    if up {
        return Some(0);
    }

    let (shift, _) = best?;
    let error = score(old, new, shift, &shared(shift), bottom, columns, keep)?;
    // Barely moving is not the same as fitting nowhere, which the user has to know about.
    let allowed = if shift == 0 { IN_PLACE } else { TOLERANCE };
    (error <= allowed).then_some(shift)
}

/// Rows inside a long run without any detail: a band the page had not painted yet, or
/// one that is blank for good. Either way a later frame is at least as good.
fn unpainted_rows(rows: &[Signature]) -> Vec<bool> {
    let shortest = (rows.len() / UNPAINTED).max(1);
    let every: Vec<usize> = (0..COLUMNS).collect();
    let flat = |row: usize| {
        let (low, high) = every.iter().fold((f32::MAX, f32::MIN), |(low, high), &column| {
            (low.min(rows[row][column]), high.max(rows[row][column]))
        });
        high - low < DETAIL
    };
    let mut marked = vec![false; rows.len()];
    let mut start = 0;
    for row in 0..=rows.len() {
        let continues = row < rows.len()
            && flat(row)
            && (row == start || max_difference(&rows[row - 1], &rows[row]) < DETAIL);
        if continues {
            continue;
        }
        if row - start >= shortest {
            marked[start..row].fill(true);
        }
        // A flat row of another shade starts a run of its own.
        start = if row < rows.len() && flat(row) { row } else { row + 1 };
    }
    marked
}

/// Whether the first frame was not the page: blank, or the page seen through a dimmed
/// overlay. Kept, it would match nothing after it and be the whole result.
fn never_shown(first: &[Signature], next: &[Signature]) -> bool {
    let blank = |rows: &[Signature]| unpainted_rows(rows).iter().all(|&row| row);
    if blank(first) {
        return !blank(next);
    }
    let sum = |rows: &[Signature]| rows.iter().flatten().sum::<f32>();
    let gain = sum(next) / sum(first).max(1.0);
    let cells = (first.len() * COLUMNS) as f32;
    let error = first
        .iter()
        .flatten()
        .zip(next.iter().flatten())
        .map(|(a, b)| (a * gain - b).abs())
        .sum::<f32>()
        / cells;
    gain > 1.1 && error < CHANGED
}

/// The same rows with only `columns`, moved to the front.
fn only(rows: &[Signature], columns: &[usize]) -> Vec<Signature> {
    rows.iter()
        .map(|row| {
            let mut kept = [0.0; COLUMNS];
            for (slot, &column) in kept.iter_mut().zip(columns) {
                *slot = row[column];
            }
            kept
        })
        .collect()
}

/// Difference per row, with nothing left out, between `new` and `old` moved up by `shift`.
/// `None` when it is not under `most` or too few rows overlap to tell.
fn total_error(
    old: &[Signature],
    new: &[Signature],
    shift: usize,
    detailed: &[usize],
    bottom: usize,
    most: f32,
) -> Option<f32> {
    // Neighbouring rows say the same. Far apart, they rule a wrong move out sooner.
    const STRIDE: usize = 16;
    let shared = &detailed[..detailed.partition_point(|&row| row + shift < bottom)];
    if shared.len() < MIN_EVIDENCE {
        return None;
    }
    let limit = most * shared.len() as f32;
    let mut total = DOUBT;
    for start in 0..STRIDE {
        for &row in shared.iter().skip(start).step_by(STRIDE) {
            total += difference(&old[row + shift], &new[row]);
            if total >= limit {
                return None;
            }
        }
    }
    Some(total / shared.len() as f32)
}

/// Mean difference between two rows, `CAP` at most per column.
fn difference(a: &Signature, b: &Signature) -> f32 {
    // In lanes, which the compiler turns into vector instructions.
    let mut sums = [0f32; 8];
    for (a, b) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        for lane in 0..8 {
            sums[lane] += (a[lane] - b[lane]).abs().min(CAP);
        }
    }
    sums.iter().sum::<f32>() / COLUMNS as f32
}

/// Mean difference between `new` and `old` moved up by `shift`, over the detailed rows
/// both frames share. `None` when too few of them overlap to tell.
fn score(
    old: &[Signature],
    new: &[Signature],
    shift: usize,
    detailed: &[usize],
    bottom: usize,
    columns: &[usize],
    keep: usize,
) -> Option<f32> {
    let shared = detailed.partition_point(|&row| row + shift < bottom);
    if shared < MIN_EVIDENCE {
        return None;
    }
    let step = shared.div_ceil(MAX_SAMPLES);
    let mut differences = [0f32; COLUMNS];
    let mut total = 0f32;
    let mut rows = 0f32;
    for &row in detailed[..shared].iter().step_by(step) {
        let (a, b) = (&old[row + shift], &new[row]);
        for (slot, &column) in differences.iter_mut().zip(columns) {
            *slot = (a[column] - b[column]).abs();
        }
        let used = &mut differences[..columns.len()];
        if keep < used.len() {
            used.select_nth_unstable_by(keep, |left, right| left.total_cmp(right));
        }
        total += used[..keep].iter().sum::<f32>() / keep as f32;
        rows += 1.0;
    }
    Some(total / rows)
}

/// The same rows, each with the one above it. The first row of a flat band looks like all the
/// rows of that band, so alone it fits many moves; with the last row of the band before, one.
fn with_row_above(detailed: &[usize], top: usize) -> Vec<usize> {
    let mut rows = Vec::with_capacity(detailed.len() * 2);
    for &row in detailed {
        if row > top && rows.last().map_or(true, |&last| last < row - 1) {
            rows.push(row - 1);
        }
        rows.push(row);
    }
    rows
}

/// A row is evidence when it has contrast along itself or against the row above it.
fn has_detail(rows: &[Signature], row: usize, columns: &[usize]) -> bool {
    let current = &rows[row];
    let mut low = f32::MAX;
    let mut high = f32::MIN;
    let mut vertical = 0f32;
    for &column in columns {
        low = low.min(current[column]);
        high = high.max(current[column]);
        if row > 0 {
            vertical = vertical.max((current[column] - rows[row - 1][column]).abs());
        }
    }
    high - low >= DETAIL || vertical >= DETAIL
}

/// Per-row luminance profile, `COLUMNS` buckets wide.
fn signatures(image: &RgbaImage) -> Vec<Signature> {
    let width = image.width() as usize;
    let mut bucket_of = vec![0usize; width];
    let mut counts = [0f32; COLUMNS];
    for (x, slot) in bucket_of.iter_mut().enumerate() {
        *slot = x * COLUMNS / width.max(1);
        counts[*slot] += 1.0;
    }
    image
        .rows()
        .map(|row| {
            let mut sums = [0f32; COLUMNS];
            for (x, Rgba([r, g, b, _])) in row.enumerate() {
                sums[bucket_of[x]] += 0.2126 * *r as f32 + 0.7152 * *g as f32 + 0.0722 * *b as f32;
            }
            for (sum, count) in sums.iter_mut().zip(counts) {
                if count > 0.0 {
                    *sum /= count;
                }
            }
            sums
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::GenericImageView;

    fn hash(value: u32) -> u32 {
        let mut hash = value.wrapping_mul(2_654_435_761);
        hash ^= hash >> 13;
        hash = hash.wrapping_mul(1_274_126_177);
        hash ^ (hash >> 16)
    }

    /// A page the way real ones look: lines of "text" separated by blank bands.
    fn page(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| {
            let line = y / 24;
            let inside = y % 24 < 12 && line % 7 != 3;
            let ink = inside && hash(line * 977 + x / 3) % 3 == 0 && hash(line) % 200 + 60 > x;
            if ink {
                Rgba([30, 30, 34, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        })
    }

    fn slice(image: &RgbaImage, top: u32, height: u32) -> RgbaImage {
        image.view(0, top, image.width(), height).to_image()
    }

    fn stitch(frames: &[RgbaImage]) -> RgbaImage {
        let mut stitcher = ScrollStitcher::new(frames[0].clone());
        for frame in &frames[1..] {
            stitcher.push(frame);
        }
        stitcher.into_image()
    }

    #[test]
    fn rebuilds_a_page_with_blank_bands() {
        let original = page(240, 1600);
        let frames: Vec<_> = [0, 37, 120, 333, 700, 950, 1200]
            .iter()
            .map(|top| slice(&original, *top, 400))
            .collect();
        assert!(stitch(&frames).as_raw() == original.as_raw());
    }

    #[test]
    fn keeps_a_sticky_header_and_footer_once() {
        let original = page(240, 1400);
        let frame = |top: u32| {
            let mut image = slice(&original, top, 400);
            for y in 0..40 {
                for x in 0..240 {
                    image.put_pixel(x, y, Rgba([(x % 200) as u8, 90, 160, 255]));
                    image.put_pixel(x, 399 - y, Rgba([160, (x % 180) as u8, 20, 255]));
                }
            }
            image
        };
        let stitched = stitch(&[frame(0), frame(150), frame(300), frame(520)]);

        assert_eq!(stitched.height(), 920);
        // Between header and footer, the page is exactly the original one.
        assert!(slice(&stitched, 40, 840).as_raw() == slice(&original, 40, 840).as_raw());
        assert!(slice(&stitched, 880, 40).as_raw() == slice(&frame(520), 360, 40).as_raw());
    }

    #[test]
    fn a_scroll_bar_does_not_break_the_match() {
        let original = page(240, 1200);
        let frame = |top: u32| {
            let mut image = slice(&original, top, 400);
            for y in (top / 4)..(top / 4 + 80) {
                for x in 234..240 {
                    image.put_pixel(x, y, Rgba([120, 120, 120, 255]));
                }
            }
            image
        };
        let mut stitcher = ScrollStitcher::new(frame(0));
        assert_eq!(stitcher.push(&frame(160)), PushOutcome::Appended(160));
        assert_eq!(stitcher.push(&frame(400)), PushOutcome::Appended(240));
        assert_eq!(stitcher.height(), 800);
    }

    #[test]
    fn a_fixed_sidebar_does_not_break_the_match() {
        let original = page(240, 1200);
        let frame = |top: u32| {
            let mut image = slice(&original, top, 400);
            for y in 0..400 {
                for x in 0..70 {
                    let value = (hash(y / 9 * 31 + x / 4) % 255) as u8;
                    image.put_pixel(x, y, Rgba([value, value, value, 255]));
                }
            }
            image
        };
        let mut stitcher = ScrollStitcher::new(frame(0));
        assert_eq!(stitcher.push(&frame(90)), PushOutcome::Appended(90));
    }

    #[test]
    fn ignores_a_frame_that_did_not_scroll() {
        let original = page(240, 800);
        let mut stitcher = ScrollStitcher::new(slice(&original, 0, 400));
        assert_eq!(stitcher.push(&slice(&original, 0, 400)), PushOutcome::Duplicate);
        assert!(!stitcher.has_scrolled());
    }

    #[test]
    fn a_blinking_caret_is_not_a_scroll() {
        let original = page(240, 800);
        let first = slice(&original, 0, 400);
        let mut blink = first.clone();
        for y in 100..118 {
            blink.put_pixel(50, y, Rgba([0, 0, 0, 255]));
            blink.put_pixel(51, y, Rgba([0, 0, 0, 255]));
        }
        let mut stitcher = ScrollStitcher::new(first);
        assert_eq!(stitcher.push(&blink), PushOutcome::Duplicate);
        assert_eq!(stitcher.height(), 400);
    }

    #[test]
    fn resumes_after_a_jump_once_the_user_scrolls_back() {
        let original = page(240, 1600);
        let mut stitcher = ScrollStitcher::new(slice(&original, 0, 400));
        assert_eq!(stitcher.push(&slice(&original, 900, 400)), PushOutcome::NoOverlap);
        assert_eq!(
            stitcher.push(&slice(&original, 200, 400)),
            PushOutcome::Appended(200)
        );
        assert!(stitcher.into_image().as_raw() == slice(&original, 0, 600).as_raw());
    }

    #[test]
    fn rejects_frames_of_a_different_size() {
        let original = page(240, 800);
        let mut stitcher = ScrollStitcher::new(slice(&original, 0, 400));
        assert_eq!(stitcher.push(&page(200, 400)), PushOutcome::NoOverlap);
    }

    #[test]
    fn uniform_frames_never_append() {
        let flat = RgbaImage::from_pixel(240, 400, Rgba([255, 255, 255, 255]));
        let mut stitcher = ScrollStitcher::new(flat.clone());
        assert_eq!(stitcher.push(&flat), PushOutcome::Duplicate);
        assert_eq!(stitcher.into_image().height(), 400);
    }

    /// What the selection overlay does to the screen: 30% black over everything.
    fn dimmed(image: &RgbaImage) -> RgbaImage {
        let mut dim = image.clone();
        for pixel in dim.pixels_mut() {
            for channel in 0..3 {
                pixel[channel] = (pixel[channel] as f32 * 0.7) as u8;
            }
        }
        dim
    }

    #[test]
    fn a_dimmed_first_frame_does_not_become_the_result() {
        let original = page(240, 1600);
        let frames = [
            dimmed(&slice(&original, 0, 400)),
            slice(&original, 0, 400),
            slice(&original, 120, 400),
            slice(&original, 300, 400),
        ];
        assert!(stitch(&frames).as_raw() == slice(&original, 0, 700).as_raw());
    }

    #[test]
    fn a_blank_first_frame_does_not_become_the_result() {
        let original = page(240, 1600);
        let frames = [
            RgbaImage::from_pixel(240, 400, Rgba([128, 128, 128, 255])),
            slice(&original, 0, 400),
            slice(&original, 120, 400),
        ];
        assert!(stitch(&frames).as_raw() == slice(&original, 0, 520).as_raw());
    }

    #[test]
    fn a_blank_frame_in_the_middle_is_left_out() {
        let original = page(240, 1600);
        let frames = [
            slice(&original, 0, 400),
            RgbaImage::from_pixel(240, 400, Rgba([128, 128, 128, 255])),
            slice(&original, 120, 400),
        ];
        assert!(stitch(&frames).as_raw() == slice(&original, 0, 520).as_raw());
    }

    /// The page as a browser shows it while it catches up: the last rows are still grey.
    fn unpainted_from(image: &RgbaImage, row: u32) -> RgbaImage {
        let mut image = image.clone();
        for y in row..image.height() {
            for x in 0..image.width() {
                image.put_pixel(x, y, Rgba([200, 200, 200, 255]));
            }
        }
        image
    }

    #[test]
    fn content_painted_after_the_scroll_replaces_the_grey_band() {
        let original = page(240, 1600);
        let frames = [
            slice(&original, 0, 400),
            unpainted_from(&slice(&original, 150, 400), 260),
            slice(&original, 150, 400),
            slice(&original, 300, 400),
        ];
        assert!(stitch(&frames).as_raw() == slice(&original, 0, 700).as_raw());
    }

    #[test]
    fn content_painted_while_still_scrolling_replaces_the_grey_band() {
        let original = page(240, 1600);
        let frames = [
            slice(&original, 0, 400),
            unpainted_from(&slice(&original, 150, 400), 260),
            slice(&original, 200, 400),
            slice(&original, 300, 400),
        ];
        assert!(stitch(&frames).as_raw() == slice(&original, 0, 700).as_raw());
    }
}
