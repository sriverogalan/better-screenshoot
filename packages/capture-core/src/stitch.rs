//! Stitches frames of a scrolling region into one tall image.
//!
//! Frames come from a user scrolling by hand, so the distance between two frames is
//! unknown and real pages are messy: blank bands, repeated rows, sticky headers and
//! footers, videos, pictures that fade in, a scroll bar, a blinking caret.
//!
//! **How far it moved.** Each frame is compared with the last one that was placed, in two
//! ways:
//!
//! * [`vote`]: every small piece that changed says which moves explain it, and the move
//!   with most votes wins when it stands out. What plays on its own (a video, a header that
//!   shrinks, a picture fading in) votes for nothing, and cannot veto the rest.
//! * [`find_shift`]: when no move stands out, as with repeated rows, all the rows are
//!   compared as a whole and nearly all of them have to fit.
//!
//! **What is kept.** The view is followed down and up, and each row of the page is taken
//! from the frame that showed it best: away from the edges, where sticky bars are and
//! content is still being painted, and the later the better.

use image::RgbaImage;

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
    /// The page so far, RGBA.
    pixels: Vec<u8>,
    /// How well each row of the page was seen; see [`ScrollStitcher::place`].
    seen: Vec<u32>,
    /// Row of the page at the top of the last placed frame.
    position: isize,
    last: Vec<Signature>,
    /// How far the last placed frame moved. `None` once a frame could not be placed.
    speed: Option<isize>,
    advanced: bool,
}

impl ScrollStitcher {
    pub fn new(first: RgbaImage) -> Self {
        let frame_height = first.height() as usize;
        let last = signatures(&first);
        Self {
            width: first.width(),
            frame_height,
            seen: (0..frame_height)
                .map(|row| view_quality(row, frame_height))
                .collect(),
            pixels: first.into_raw(),
            position: 0,
            last,
            speed: None,
            advanced: false,
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height the finished image would have right now.
    pub fn height(&self) -> u32 {
        self.seen.len() as u32
    }

    /// Row of the page at the top of the last placed frame. Negative above the start.
    pub fn position(&self) -> isize {
        self.position
    }

    /// Whether at least one scroll step was stitched.
    pub fn has_scrolled(&self) -> bool {
        self.advanced
    }

    /// Adds what `frame` shows, if it overlaps the last placed frame.
    pub fn push(&mut self, frame: &RgbaImage) -> PushOutcome {
        if frame.width() != self.width || frame.height() as usize != self.frame_height {
            return PushOutcome::NoOverlap;
        }
        let next = signatures(frame);
        let speed = self.speed.take();
        let shift = match vote(&self.last, &next) {
            Vote::Moved(rows) => rows,
            Vote::Still => 0,
            Vote::Unclear(ballot) => match past_blank(&self.last, &next) {
                Some(rows) => rows,
                None => match ballot.settle(find_shift(&self.last, &next), speed) {
                    Shift::Down(rows) => rows as isize,
                    Shift::Up(rows) => -(rows as isize),
                    Shift::Repainted => 0,
                    Shift::None => {
                        self.speed = Some(0);
                        return PushOutcome::Duplicate;
                    }
                    Shift::Unknown if !self.advanced && never_shown(&self.last, &next) => {
                        *self = Self::new(frame.clone());
                        return PushOutcome::Duplicate;
                    }
                    Shift::Unknown => return PushOutcome::NoOverlap,
                },
            },
        };

        let end = self.position + shift + self.frame_height as isize;
        let added = (end - self.seen.len() as isize).max(0) as usize;
        if self.seen.len() + added > MAX_STITCHED_HEIGHT as usize {
            return PushOutcome::Full;
        }
        self.speed = Some(shift);
        self.position += shift;
        self.place(frame, &next, shift);
        self.last = next;
        if added == 0 {
            return PushOutcome::Duplicate;
        }
        self.advanced = true;
        PushOutcome::Appended(added)
    }

    /// Writes the rows of `frame` that show the page at least as well as what is there. A
    /// row is seen best away from the edges of the view. In a sticky bar, or while it is
    /// not painted, it is not seen at all, and only fills what was never seen.
    fn place(&mut self, frame: &RgbaImage, next: &[Signature], shift: isize) {
        let stride = self.width as usize * 4;
        let height = self.frame_height;
        let (header, footer) = if shift != 0 {
            (
                static_rows(self.last.iter().zip(next), height / 2),
                static_rows(self.last.iter().rev().zip(next.iter().rev()), height / 2),
            )
        } else {
            (0, 0)
        };
        // The last frame may have left its sticky bar at the end of the page.
        for row in height - footer..height {
            let at = self.position - shift + row as isize;
            if let Some(seen) = usize::try_from(at)
                .ok()
                .and_then(|at| self.seen.get_mut(at))
            {
                if *seen <= view_quality(row, height) {
                    *seen = COVERED;
                }
            }
        }
        let blank = unpainted_rows(next);
        for (row, pixels) in frame.as_raw().chunks_exact(stride).enumerate() {
            let Ok(at) = usize::try_from(self.position + row as isize) else {
                // Above where the capture started.
                continue;
            };
            let mut quality = view_quality(row, height);
            if row < header || row >= height - footer {
                quality = COVERED;
            } else if blank[row] && quality < view_quality(height / 2, height) {
                // Only near the edges: what is still blank further in, is blank.
                quality = BLANK;
            }
            if at >= self.seen.len() {
                self.pixels.extend_from_slice(pixels);
                self.seen.push(quality);
            } else if quality >= self.seen[at] {
                self.pixels[at * stride..][..stride].copy_from_slice(pixels);
                self.seen[at] = quality;
            }
        }
    }

    pub fn into_image(self) -> RgbaImage {
        RgbaImage::from_raw(self.width, self.seen.len() as u32, self.pixels)
            .expect("rows are always added whole")
    }
}

/// A sticky bar is over it.
const COVERED: u32 = 0;
/// Nothing in it, or not painted yet.
const BLANK: u32 = 1;

/// Rows between a row and the closest edge of the view. All the same in the middle third,
/// where the last look is the best one.
fn view_quality(row: usize, height: usize) -> u32 {
    (row.min(height - 1 - row).min(height / 3) + 2) as u32
}

enum Vote {
    /// Rows the content moved up; negative when the user scrolled back.
    Moved(isize),
    /// What changed does not move, and most of the view is where it was.
    Still,
    Unclear(Ballot),
}

/// Share of the votes of every move, from the longest one up to the longest one down.
#[derive(Default)]
struct Ballot {
    shares: Vec<f32>,
    /// The same, less for the moves that leave a part of the view without explaining.
    weights: Vec<f32>,
    /// The same without asking for a minimum of votes.
    fits: Vec<f32>,
    /// Whether a move with few votes can be believed.
    likely: bool,
    /// Whether every edge is where it was.
    in_place: bool,
}

impl Ballot {
    /// The best move, its share, and how close the best one that is not next to it comes,
    /// as a part of that share.
    fn result(&self) -> Option<(isize, f32, f32)> {
        let (best, &weight) = self
            .weights
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))?;
        let rival = self
            .weights
            .iter()
            .enumerate()
            .filter(|(index, _)| index.abs_diff(best) > 3)
            .map(|(_, weight)| *weight)
            .fold(0.0, f32::max);
        let share = self.shares[best];
        Some((
            best as isize - (self.shares.len() / 2) as isize,
            share,
            share * rival / weight.max(f32::MIN_POSITIVE),
        ))
    }

    /// On repeated rows, several moves are nearly as good. Then it is the one about as fast
    /// as the one before, `speed`: a page does not change its speed much in one frame.
    fn close_to(&self, speed: isize) -> Shift {
        let middle = (self.shares.len() / 2) as isize;
        let reach = (speed.abs() / 3).max(12);
        let near = (middle + speed - reach).max(0)..=middle + speed + reach;
        let most = self.weights.iter().copied().fold(0.0, f32::max);
        near.filter_map(|index| Some((index as usize, *self.weights.get(index as usize)?)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|&(index, weight)| weight >= most * 0.8 && self.shares[index] >= CLEAR)
            .map_or(Shift::Unknown, |(index, _)| {
                Shift::by(index as isize - middle)
            })
    }

    /// Checks the move found by comparing whole rows. One with few votes fitted by chance,
    /// or because hardly any rows were left to compare.
    fn settle(&self, compared: Shift, speed: Option<isize>) -> Shift {
        match (self.check(compared), speed) {
            (Shift::Unknown, Some(speed)) => self.close_to(speed),
            (found, _) => found,
        }
    }

    fn check(&self, compared: Shift) -> Shift {
        let Some((best, share, rival)) = self.result() else {
            return match compared {
                Shift::Unknown if self.in_place => Shift::None,
                other => other,
            };
        };
        let middle = self.shares.len() / 2;
        let backed = |rows: usize| {
            let fit = self.fits[middle + rows];
            fit >= 0.85 || (fit >= 0.5 && self.shares[middle + rows] >= share * 0.7)
        };
        match compared {
            Shift::Down(rows) if backed(rows) => compared,
            Shift::Down(_) | Shift::Unknown if share < 0.25 => Shift::Unknown,
            Shift::Unknown if !self.likely => compared,
            Shift::Down(_) | Shift::Unknown if rival <= share * 0.8 => Shift::by(best),
            Shift::Down(_) => Shift::Unknown,
            other => other,
        }
    }
}

/// Part of its votes that any other move may have for the best one to be alone.
const ALONE: f32 = 0.25;
/// Difference under which two cells are the same content.
const SAME: f32 = 4.0;
/// Rows that vote. They are spread over the view; more only cost time.
const VOTING_ROWS: usize = 200;
/// Votes needed to believe a move.
const MIN_VOTES: f32 = 24.0;
/// Share of the votes from which a long move is believed.
const CLEAR: f32 = 0.35;
/// And what part of all the votes. A move by nearly a whole view leaves a few rows to
/// compare, and some move always fits a few rows.
const LEAST_VOTES: f32 = 0.12;
/// How much what came into view counts against a move, next to what does not fit. On
/// repeated rows, a long move that skips a video must not beat the one that scrolls it.
const UNEXPLAINED: f32 = 0.4;

/// The move most of the changed content agrees on.
///
/// A cell votes for a move when it and the one above it are in the old frame, that much
/// lower. Cells without an edge fit anywhere, and those that did not change are a sidebar
/// or a sticky bar, so neither votes.
fn vote(old: &[Signature], new: &[Signature]) -> Vote {
    let height = new.len() as isize;
    let (mut rows, mut masks) = (Vec::new(), Vec::new());
    // Per column: a sidebar that stays says nothing about the text next to it.
    let (mut changed, mut unchanged) = ([0f32; COLUMNS], [0f32; COLUMNS]);
    for row in 1..new.len() {
        let mut mask = [0f32; COLUMNS];
        let mut any = false;
        for column in 0..COLUMNS - EDGE {
            let (above, here) = (new[row - 1][column], new[row][column]);
            if (here - above).abs() < SAME {
                continue;
            }
            let same = (here - old[row][column]).abs() < SAME
                && (above - old[row - 1][column]).abs() < SAME;
            if same {
                unchanged[column] += 1.0;
            } else {
                changed[column] += 1.0;
                mask[column] = 1.0;
                any = true;
            }
        }
        if any {
            rows.push(row);
            masks.push(mask);
        }
    }
    let around: f32 = (0..COLUMNS)
        .filter(|&column| changed[column] > 0.0)
        .map(|column| unchanged[column])
        .sum();
    let (changed, unchanged): (f32, f32) = (changed.iter().sum(), unchanged.iter().sum());
    if changed < MIN_VOTES {
        return Vote::Unclear(Ballot {
            in_place: unchanged >= MIN_VOTES * 4.0,
            ..Ballot::default()
        });
    }
    // Text drawn again a little differently, with most of it where it was.
    if around >= changed * 4.0 {
        return Vote::Still;
    }

    let step = rows.len().div_ceil(VOTING_ROWS);
    let voters: Vec<(isize, &Signature, f32)> = rows
        .iter()
        .zip(&masks)
        .step_by(step)
        .map(|(&row, mask)| (row as isize, mask, mask.iter().sum()))
        .collect();
    let all: f32 = voters.iter().map(|(_, _, cells)| cells).sum();

    // A few cells that fit by chance must not beat many that fit.
    let doubt = 8.0 + all * 0.03;
    let tally = |shift: isize| {
        let (mut votes, mut cells) = (0.0, 0.0);
        for &(row, mask, count) in &voters {
            let from = row + shift;
            if from < 1 || from >= height {
                continue;
            }
            let (row, from) = (row as usize, from as usize);
            votes += agreeing(&new[row], &old[from], &new[row - 1], &old[from - 1], mask);
            cells += count;
        }
        let enough = votes >= MIN_VOTES.max(all * LEAST_VOTES);
        let votes_that_count = if enough { votes } else { 0.0 };
        (
            votes_that_count / (cells + doubt),
            votes_that_count / (cells + doubt + (all - cells) * UNEXPLAINED),
            votes / f32::max(cells, 1.0),
            votes / (cells + doubt + (all - cells) * UNEXPLAINED),
        )
    };
    let moves: Vec<isize> = (1 - height..height).collect();
    let mut ballot = Ballot::default();
    let mut raw = Vec::with_capacity(moves.len());
    for (share, weight, fit, any) in in_parallel(&moves, tally) {
        raw.push(any);
        ballot.shares.push(share);
        ballot.weights.push(weight);
        ballot.fits.push(fit);
    }
    let (best, share, rival) = ballot.result().expect("there is a move to try");
    let stands_out =
        (share >= 0.25 && rival <= share * 0.5) || (share >= 0.6 && rival <= share * 0.75);
    // Labels that look alike can agree on a move with everything around them against it.
    ballot.likely = share >= CLEAR || best.unsigned_abs() <= new.len() / 4;
    // With a large video, few votes are left, but they all go to the same move.
    let index = (best + height - 1) as usize;
    let others = raw
        .iter()
        .enumerate()
        .filter(|(other, _)| other.abs_diff(index) > 3)
        .map(|(_, weight)| *weight)
        .fold(0.0, f32::max);
    let alone = share > 0.0 && others <= raw[index] * ALONE;
    if alone || stands_out && ballot.likely {
        return Vote::Moved(best);
    }
    // A video, or a picture that fades in, over a page that is not moving. Or all the text
    // drawn again, with as much of it the same as not.
    let stayed = unchanged >= changed || around >= changed * 0.5;
    if share < 0.25 && stayed && unchanged >= MIN_VOTES {
        return Vote::Still;
    }
    Vote::Unclear(ballot)
}

/// Cells of `mask` where both pairs of rows are the same.
fn agreeing(a: &Signature, b: &Signature, c: &Signature, d: &Signature, mask: &Signature) -> f32 {
    // In lanes, which the compiler turns into vector instructions.
    let mut sums = [0f32; 8];
    for start in (0..COLUMNS).step_by(8) {
        for lane in 0..8 {
            let i = start + lane;
            let fits = ((a[i] - b[i]).abs() < SAME) & ((c[i] - d[i]).abs() < SAME);
            sums[lane] += mask[i] * f32::from(u8::from(fits));
        }
    }
    sums.iter().sum()
}

/// The move between a view with nothing in it and one with something. The blank part that
/// went by cannot be measured, so this is the shortest move that explains it.
fn past_blank(old: &[Signature], new: &[Signature]) -> Option<isize> {
    let height = new.len();
    let every: Vec<usize> = (0..COLUMNS - EDGE).collect();
    let content = |rows: &[Signature]| -> Option<(usize, usize)> {
        let mut marked = (0..height).filter(|&row| has_detail(rows, row, &every));
        let first = marked.next()?;
        Some((first, marked.last().unwrap_or(first)))
    };
    // Seen backwards, what went out by the top came in by the top.
    let (blank, (first, last), sign) = match (content(old), content(new)) {
        (None, Some(found)) => (old, found, 1),
        (Some(found), None) => (new, found, -1),
        _ => return None,
    };
    let (above, below) = (first, height - 1 - last);
    let shown = if sign > 0 { new } else { old };
    let (empty, shift) = if above >= below {
        (0, (height - first) as isize)
    } else {
        (height - 1, -((last + 1) as isize))
    };
    // More than an edge of content at once is a page that was not painted.
    let same_paper = max_difference(&blank[empty], &shown[empty]) < CHANGED;
    (same_paper && shift.unsigned_abs() <= height / 3).then_some(shift * sign)
}

enum Shift {
    Down(usize),
    /// Only from [`Ballot::settle`].
    Up(usize),
    None,
    /// Nothing moved, but a band that was blank has its content now.
    Repainted,
    Unknown,
}

impl Shift {
    fn by(rows: isize) -> Self {
        match rows {
            0 => Self::None,
            1.. => Self::Down(rows as usize),
            _ => Self::Up(rows.unsigned_abs()),
        }
    }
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
        let (low, high) = every
            .iter()
            .fold((f32::MAX, f32::MIN), |(low, high), &column| {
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
        start = if row < rows.len() && flat(row) {
            row
        } else {
            row + 1
        };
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

/// Runs `work` over `items` on a few threads and keeps the order.
fn in_parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(T) -> R + Sync) -> Vec<R>
where
    T: Copy,
{
    const THREADS: usize = 4;
    let part = items.len().div_ceil(THREADS).max(1);
    std::thread::scope(|scope| {
        let running: Vec<_> = items
            .chunks(part)
            .map(|items| scope.spawn(|| items.iter().copied().map(&work).collect::<Vec<R>>()))
            .collect();
        running
            .into_iter()
            .flat_map(|thread| thread.join().expect("a comparison does not panic"))
            .collect()
    })
}

/// Per-row luminance profile, `COLUMNS` buckets wide.
fn signatures(image: &RgbaImage) -> Vec<Signature> {
    let width = image.width() as usize;
    // First pixel of each bucket: the ones `x * COLUMNS / width` puts in it.
    let starts: Vec<usize> = (0..=COLUMNS)
        .map(|bucket| (bucket * width).div_ceil(COLUMNS))
        .collect();
    let rows: Vec<&[u8]> = image.as_raw().chunks_exact(width.max(1) * 4).collect();
    in_parallel(&rows, |row| {
        let mut profile = [0f32; COLUMNS];
        for (bucket, value) in profile.iter_mut().enumerate() {
            let pixels = &row[starts[bucket] * 4..starts[bucket + 1] * 4];
            let (mut red, mut green, mut blue) = (0u32, 0u32, 0u32);
            for pixel in pixels.chunks_exact(4) {
                red += pixel[0] as u32;
                green += pixel[1] as u32;
                blue += pixel[2] as u32;
            }
            if !pixels.is_empty() {
                let sum = 0.2126 * red as f32 + 0.7152 * green as f32 + 0.0722 * blue as f32;
                *value = sum / (pixels.len() / 4) as f32;
            }
        }
        profile
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{GenericImageView, Rgba};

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
        assert_eq!(
            stitcher.push(&slice(&original, 0, 400)),
            PushOutcome::Duplicate
        );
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
        assert_eq!(
            stitcher.push(&slice(&original, 900, 400)),
            PushOutcome::NoOverlap
        );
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
