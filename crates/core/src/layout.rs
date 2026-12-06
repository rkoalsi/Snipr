//! Put recognised lines back into reading order and join them into text.

use crate::engine::TextLine;

/// How rows of text are joined into the final string.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JoinMode {
    /// One output line per visual row (the default).
    #[default]
    KeepLineBreaks,
    /// Merge everything into one paragraph, re-joining words that were
    /// hyphenated across a line break.
    Paragraph,
}

/// Two boxes belong to the same visual row when their vertical overlap is
/// more than this fraction of the shorter box's height.
const SAME_ROW_OVERLAP: f64 = 0.5;

/// Group lines into visual rows in reading order: rows top to bottom, and
/// the pieces within a row left to right. Lines with more than 50% vertical
/// overlap (relative to the shorter one) share a row, which handles table
/// cells and multi-column layouts that the engine reports as separate lines.
pub fn order_rows(lines: &[TextLine]) -> Vec<Vec<&TextLine>> {
    let mut sorted: Vec<&TextLine> = lines.iter().filter(|l| !l.text.trim().is_empty()).collect();
    sorted.sort_by(|a, b| a.bbox.y.cmp(&b.bbox.y).then(a.bbox.x.cmp(&b.bbox.x)));

    let mut rows: Vec<Vec<&TextLine>> = Vec::new();
    let mut row_box = None;
    for line in sorted {
        let joins_row = row_box.is_some_and(|rb: crate::Rect| {
            let min_h = rb.height.min(line.bbox.height).max(1) as f64;
            rb.vertical_overlap(&line.bbox) as f64 > SAME_ROW_OVERLAP * min_h
        });
        if joins_row {
            rows.last_mut().expect("row exists").push(line);
            // Track the first line's box rather than the growing union so a
            // tall item can't swallow the next row.
        } else {
            rows.push(vec![line]);
            row_box = Some(line.bbox);
        }
    }
    for row in &mut rows {
        row.sort_by_key(|l| l.bbox.x);
    }
    rows
}

/// Join recognised lines into the final clipboard text.
pub fn join_lines(lines: &[TextLine], mode: JoinMode) -> String {
    let rows: Vec<String> = order_rows(lines)
        .into_iter()
        .map(|row| row.iter().map(|l| l.text.trim()).collect::<Vec<_>>().join(" "))
        .collect();

    match mode {
        JoinMode::KeepLineBreaks => rows.join("\n"),
        JoinMode::Paragraph => {
            let mut out = String::new();
            for row in rows {
                if out.is_empty() {
                    out.push_str(&row);
                    continue;
                }
                let continues_word = out.ends_with('-')
                    && out[..out.len() - 1].ends_with(|c: char| c.is_alphabetic())
                    && row.starts_with(|c: char| c.is_lowercase());
                if continues_word {
                    out.pop();
                } else {
                    out.push(' ');
                }
                out.push_str(&row);
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rect;

    fn line(text: &str, x: u32, y: u32, w: u32, h: u32) -> TextLine {
        TextLine::new(text, Rect::new(x, y, w, h))
    }

    #[test]
    fn sorts_top_to_bottom() {
        let lines =
            vec![line("third", 0, 100, 50, 20), line("first", 0, 0, 50, 20), line("second", 0, 50, 50, 20)];
        assert_eq!(join_lines(&lines, JoinMode::KeepLineBreaks), "first\nsecond\nthird");
    }

    #[test]
    fn groups_overlapping_lines_into_one_row_left_to_right() {
        // Two table cells on the same row, slightly misaligned vertically.
        let lines = vec![
            line("Price", 300, 12, 60, 20),
            line("Item", 0, 10, 40, 20),
            line("Apple", 0, 40, 50, 20),
            line("$1.00", 300, 43, 50, 20),
        ];
        assert_eq!(join_lines(&lines, JoinMode::KeepLineBreaks), "Item Price\nApple $1.00");
    }

    #[test]
    fn small_overlap_starts_a_new_row() {
        // Overlap is 5px of a 20px line (25%), below the 50% threshold.
        let lines = vec![line("top", 0, 0, 50, 20), line("bottom", 100, 15, 50, 20)];
        assert_eq!(join_lines(&lines, JoinMode::KeepLineBreaks), "top\nbottom");
    }

    #[test]
    fn overlap_is_relative_to_the_shorter_line() {
        // A small superscript-ish label fully inside a tall line's band.
        let lines = vec![line("Big", 0, 0, 50, 60), line("tiny", 60, 20, 20, 10)];
        assert_eq!(join_lines(&lines, JoinMode::KeepLineBreaks), "Big tiny");
    }

    #[test]
    fn paragraph_mode_merges_and_dehyphenates() {
        let lines = vec![
            line("The quick brown fox jum-", 0, 0, 200, 20),
            line("ps over the lazy", 0, 30, 200, 20),
            line("dog. Well-", 0, 60, 200, 20),
            line("Known", 0, 90, 200, 20),
        ];
        assert_eq!(
            join_lines(&lines, JoinMode::Paragraph),
            "The quick brown fox jumps over the lazy dog. Well- Known"
        );
    }

    #[test]
    fn empty_and_blank_lines_are_dropped() {
        assert_eq!(join_lines(&[], JoinMode::KeepLineBreaks), "");
        let lines = vec![line("  ", 0, 0, 10, 10), line("ok", 0, 20, 10, 10)];
        assert_eq!(join_lines(&lines, JoinMode::KeepLineBreaks), "ok");
    }
}
