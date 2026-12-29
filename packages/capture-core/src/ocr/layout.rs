//! Puts recognized words in reading order: paragraphs, lines and columns.

use super::{OcrLine, OcrWord};

/// Vertical distance between the centres of two words that still share a line, over the
/// height of the smaller one.
const SAME_LINE: f64 = 0.5;
/// Horizontal space that separates two pieces of a line, over the height of its words.
const WIDE_GAP: f64 = 1.0;
/// Extra vertical space that starts a new paragraph, over the height of a line.
const PARAGRAPH_GAP: f64 = 0.9;
/// And how much more than the usual distance between lines it has to be, so a list or a
/// table with a lot of space does not get a blank line after each row.
const PARAGRAPH_PITCH: f64 = 1.25;
/// Lines needed on both sides of an empty strip to take it as the space between columns.
const COLUMN_LINES: usize = 3;
/// Words per line from which a side reads as prose and not as the cells of a table.
const PROSE_WORDS: f64 = 3.0;
/// Two rows of a table are level within this distance, over the height of a line.
const LEVEL: f64 = 0.25;
/// Share of level lines from which two sides are the columns of one table.
const TABLE_SHARE: f64 = 0.7;

/// Words next to each other on the same line, left to right.
struct Segment {
    words: Vec<OcrWord>,
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
}

impl Segment {
    fn new(word: OcrWord) -> Self {
        Self {
            left: word.x,
            right: word.x + word.width,
            top: word.y,
            bottom: word.y + word.height,
            words: vec![word],
        }
    }

    fn push(&mut self, word: OcrWord) {
        self.right = self.right.max(word.x + word.width);
        self.top = self.top.min(word.y);
        self.bottom = self.bottom.max(word.y + word.height);
        self.words.push(word);
    }

    fn height(&self) -> f64 {
        self.bottom - self.top
    }

    fn center(&self) -> f64 {
        (self.top + self.bottom) / 2.0
    }
}

/// Turns loose words, in pixels, into lines in reading order.
pub(super) fn layout_words(words: Vec<OcrWord>) -> Vec<OcrLine> {
    let mut lines = Vec::new();
    read_region(segments(words), &mut lines);
    lines
}

/// The lines as text, ready to paste.
pub(super) fn lines_to_text(lines: &[OcrLine]) -> String {
    let mut output = String::new();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            output.push_str(if line.paragraph_start { "\n\n" } else { "\n" });
        }
        for (position, word) in line.words.iter().enumerate() {
            if position > 0 {
                output.push(' ');
            }
            output.push_str(&word.text);
        }
    }
    output
}

fn segments(mut words: Vec<OcrWord>) -> Vec<Segment> {
    words.retain(|word| !word.text.trim().is_empty() && word.height > 0.0);
    words.sort_by(|a, b| a.x.total_cmp(&b.x));

    let mut segments: Vec<Segment> = Vec::new();
    for word in words {
        let center = word.y + word.height / 2.0;
        let closest = segments
            .iter_mut()
            .filter_map(|segment| {
                let last = segment.words.last()?;
                let small = last.height.min(word.height);
                let tall = last.height.max(word.height);
                let gap = word.x - segment.right;
                let level = (last.y + last.height / 2.0 - center).abs() <= small * SAME_LINE;
                (level && gap.abs() <= tall * WIDE_GAP).then_some((gap.abs(), segment))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match closest {
            Some((_, segment)) => segment.push(word),
            None => segments.push(Segment::new(word)),
        }
    }
    segments
}

/// Reads a region from top to bottom. Where it is laid out in columns, one after another.
fn read_region(segments: Vec<Segment>, lines: &mut Vec<OcrLine>) {
    if segments.is_empty() {
        return;
    }
    let gutter = median_height(&segments) * WIDE_GAP;
    let parts = split_bands(segments, gutter);
    for part in parts {
        match column_cut(&part, gutter) {
            Some(cut) => {
                let (left, right) = part.into_iter().partition(|segment| segment.right <= cut);
                read_region(left, lines);
                read_region(right, lines);
            }
            None => read_rows(part, lines),
        }
    }
}

fn median_height(segments: &[Segment]) -> f64 {
    let mut heights: Vec<f64> = segments.iter().map(Segment::height).collect();
    heights.sort_by(f64::total_cmp);
    heights[heights.len() / 2]
}

/// Splits a region where its columns begin and end, such as under a title that goes
/// across all of them.
fn split_bands(mut segments: Vec<Segment>, gutter: f64) -> Vec<Vec<Segment>> {
    segments.sort_by(|a, b| a.center().total_cmp(&b.center()));

    // Segments that overlap vertically cannot be told apart by height.
    let mut bands: Vec<Vec<Segment>> = Vec::new();
    let mut bottom = f64::NEG_INFINITY;
    for segment in segments {
        // Boxes are a little taller than the letters, so close lines overlap a bit.
        let slack = segment.height() * LEVEL;
        let segment_bottom = segment.bottom;
        match bands.last_mut() {
            Some(band) if segment.top + slack < bottom => band.push(segment),
            _ => bands.push(vec![segment]),
        }
        bottom = bottom.max(segment_bottom);
    }

    let mut parts: Vec<Vec<Segment>> = Vec::new();
    let mut covered: Vec<(f64, f64)> = Vec::new();
    for band in bands {
        let own = cover(band.iter().map(|s| (s.left, s.right)).collect());
        let joined = cover(covered.iter().chain(&own).copied().collect());
        let had = !gaps(&covered, gutter).is_empty();
        let has = !gaps(&own, gutter).is_empty();
        let keeps = !gaps(&joined, gutter).is_empty();
        match parts.last_mut() {
            Some(part) if (had && keeps) || (!had && !has) => {
                part.extend(band);
                covered = joined;
            }
            _ => {
                parts.push(band);
                covered = own;
            }
        }
    }
    parts
}

/// Joins intervals that touch.
fn cover(mut intervals: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut covered: Vec<(f64, f64)> = Vec::new();
    for (start, end) in intervals {
        match covered.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => covered.push((start, end)),
        }
    }
    covered
}

/// Empty strips between what is covered, as wide as `gutter` or more, the widest first.
fn gaps(covered: &[(f64, f64)], gutter: f64) -> Vec<(f64, f64)> {
    let mut gaps: Vec<(f64, f64)> = covered
        .windows(2)
        .map(|pair| (pair[0].1, pair[1].0))
        .filter(|(start, end)| end - start >= gutter)
        .collect();
    gaps.sort_by(|a, b| (b.1 - b.0).total_cmp(&(a.1 - a.0)));
    gaps
}

/// Where to cut a region into two columns, or `None` when it reads by rows.
fn column_cut(segments: &[Segment], gutter: f64) -> Option<f64> {
    let covered = cover(segments.iter().map(|s| (s.left, s.right)).collect());
    gaps(&covered, gutter)
        .into_iter()
        .map(|(start, end)| (start + end) / 2.0)
        .find(|cut| {
            let (left, right): (Vec<&Segment>, Vec<&Segment>) =
                segments.iter().partition(|segment| segment.right <= *cut);
            are_columns(&left, &right)
        })
}

fn are_columns(left: &[&Segment], right: &[&Segment]) -> bool {
    let (left_rows, right_rows) = (row_centers(left), row_centers(right));
    if left_rows.len() < COLUMN_LINES || right_rows.len() < COLUMN_LINES {
        return false;
    }
    let words_per_line = |side: &[&Segment], rows: usize| {
        side.iter().map(|s| s.words.len()).sum::<usize>() as f64 / rows as f64
    };
    if words_per_line(left, left_rows.len()) >= PROSE_WORDS
        && words_per_line(right, right_rows.len()) >= PROSE_WORDS
    {
        return true;
    }
    // Short pieces on both sides: a table when its rows are level, and otherwise things
    // that have nothing to do with each other, like a sidebar and the page beside it.
    let (few, many) = if left_rows.len() <= right_rows.len() {
        (left_rows, right_rows)
    } else {
        (right_rows, left_rows)
    };
    let level = few
        .iter()
        .filter(|(center, height)| {
            many.iter()
                .any(|(other, _)| (other - center).abs() <= height * LEVEL)
        })
        .count();
    (level as f64) < few.len() as f64 * TABLE_SHARE
}

/// Centre and height of each line of one side.
fn row_centers(side: &[&Segment]) -> Vec<(f64, f64)> {
    let mut all: Vec<(f64, f64)> = side.iter().map(|s| (s.center(), s.height())).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.dedup_by(|next, kept| next.0 - kept.0 <= next.1.min(kept.1) * SAME_LINE);
    all
}

fn read_rows(mut segments: Vec<Segment>, lines: &mut Vec<OcrLine>) {
    segments.sort_by(|a, b| a.center().total_cmp(&b.center()));
    let mut rows: Vec<Vec<Segment>> = Vec::new();
    for segment in segments {
        let same_row = rows.last().is_some_and(|row| {
            let first = &row[0];
            segment.center() - first.center() <= first.height().min(segment.height()) * SAME_LINE
        });
        if same_row {
            rows.last_mut().unwrap().push(segment);
        } else {
            rows.push(vec![segment]);
        }
    }

    let centers: Vec<f64> = rows.iter().map(|row| row[0].center()).collect();
    let mut pitches: Vec<f64> = centers.windows(2).map(|pair| pair[1] - pair[0]).collect();
    pitches.sort_by(f64::total_cmp);
    // With two lines there is nothing to compare their distance with.
    let usual_pitch = match pitches.len() {
        0 | 1 => 0.0,
        count => pitches[(count - 1) / 2],
    };

    let mut previous: Option<(f64, f64)> = None;
    for (index, mut row) in rows.into_iter().enumerate() {
        row.sort_by(|a, b| a.left.total_cmp(&b.left));
        let top = row.iter().map(|s| s.top).fold(f64::INFINITY, f64::min);
        let bottom = row.iter().map(|s| s.bottom).fold(0.0, f64::max);
        let paragraph_start = match previous {
            Some((last_top, last_bottom)) => {
                top - last_bottom > (last_bottom - last_top).max(bottom - top) * PARAGRAPH_GAP
                    && centers[index] - centers[index - 1] > usual_pitch * PARAGRAPH_PITCH
            }
            // Another column, or what comes before or after the columns.
            None => true,
        };
        previous = Some((top, bottom));
        lines.push(OcrLine {
            paragraph_start,
            words: row.into_iter().flat_map(|segment| segment.words).collect(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEIGHT: f64 = 20.0;

    /// A line of text, each letter 10 px wide.
    fn line(text: &str, x: f64, y: f64) -> Vec<OcrWord> {
        let mut at = x;
        text.split(' ')
            .map(|word| {
                let width = word.chars().count() as f64 * 10.0;
                let placed = OcrWord {
                    text: word.into(),
                    x: at,
                    y,
                    width,
                    height: HEIGHT,
                };
                at += width + 6.0;
                placed
            })
            .collect()
    }

    fn read(lines: Vec<Vec<OcrWord>>) -> String {
        lines_to_text(&layout_words(lines.concat()))
    }

    #[test]
    fn orders_lines_top_to_bottom_and_words_left_to_right() {
        let mut words = [
            line("second line", 10.0, 40.0),
            line("first line", 10.0, 10.0),
        ]
        .concat();
        words.reverse();
        assert_eq!(read(vec![words]), "first line\nsecond line");
    }

    #[test]
    fn joins_pieces_of_a_line_that_are_far_apart() {
        let text = read(vec![line("Total", 10.0, 10.0), line("42", 400.0, 12.0)]);
        assert_eq!(text, "Total 42");
    }

    #[test]
    fn separates_paragraphs_with_a_blank_line() {
        let text = read(vec![
            line("Title", 10.0, 10.0),
            line("Body one", 10.0, 70.0),
            line("Body two", 10.0, 96.0),
        ]);
        assert_eq!(text, "Title\n\nBody one\nBody two");
    }

    #[test]
    fn a_list_with_a_lot_of_space_has_no_blank_lines() {
        let rows = (0..4).map(|row| line(&format!("item {row}"), 10.0, 45.0 * row as f64));
        assert_eq!(read(rows.collect()), "item 0\nitem 1\nitem 2\nitem 3");
    }

    #[test]
    fn reads_columns_of_prose_one_after_another() {
        let mut lines = vec![line(
            "A title that goes across both of the columns",
            10.0,
            10.0,
        )];
        for row in 0..4 {
            let y = 60.0 + 26.0 * row as f64;
            lines.push(line(&format!("left column line {row}"), 10.0, y));
            lines.push(line(&format!("right column line {row}"), 300.0, y));
        }
        assert_eq!(
            read(lines),
            "A title that goes across both of the columns\n\n\
             left column line 0\nleft column line 1\nleft column line 2\nleft column line 3\n\n\
             right column line 0\nright column line 1\nright column line 2\nright column line 3"
        );
    }

    #[test]
    fn reads_a_table_by_rows() {
        let mut lines = Vec::new();
        for row in 0..4 {
            let y = 10.0 + 30.0 * row as f64;
            lines.push(line(&format!("name{row}"), 10.0, y));
            lines.push(line(&format!("{row}0"), 300.0, y));
        }
        assert_eq!(read(lines), "name0 00\nname1 10\nname2 20\nname3 30");
    }

    #[test]
    fn reads_a_sidebar_apart_from_the_page_beside_it() {
        let mut lines = Vec::new();
        for row in 0..4 {
            lines.push(line(&format!("file{row}"), 10.0, 10.0 + 41.0 * row as f64));
        }
        for row in 0..6 {
            let y = 18.0 + 26.0 * row as f64;
            lines.push(line(&format!("code line {row}"), 300.0, y));
        }
        assert_eq!(
            read(lines).replace("\n\n", "\n"),
            "file0\nfile1\nfile2\nfile3\ncode line 0\ncode line 1\ncode line 2\n\
             code line 3\ncode line 4\ncode line 5"
        );
    }

    #[test]
    fn nothing_to_read_gives_no_lines() {
        assert!(layout_words(Vec::new()).is_empty());
        assert!(layout_words(line(" ", 0.0, 0.0)).is_empty());
    }
}
