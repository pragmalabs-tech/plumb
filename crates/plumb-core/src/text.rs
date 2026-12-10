//! Positions: byte offsets in, 1-based line and char column out.
//!
//! Columns count chars, not bytes (format-spec §6), so `·` and `€` count as one.

use std::ops::Range;

use serde::Serialize;

/// A 1-based line and column. The column counts chars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct Pos {
    pub line: u32,
    pub col: u32,
}

/// A range in one file. Byte offsets are kept for edit-by-position patches;
/// only line and column are serialised.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Span {
    #[serde(skip)]
    pub start: u32,
    #[serde(skip)]
    pub end: u32,
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

impl Span {
    pub fn pos(&self) -> Pos {
        Pos {
            line: self.line,
            col: self.col,
        }
    }

    pub fn range(&self) -> Range<usize> {
        self.start as usize..self.end as usize
    }
}

/// Maps byte offsets in one file's text to [`Pos`]. Built once per parse.
#[derive(Debug, Clone)]
pub struct LineIndex<'a> {
    text: &'a str,
    /// Byte offset where each line starts. Always starts with 0.
    starts: Vec<u32>,
}

impl<'a> LineIndex<'a> {
    pub fn new(text: &'a str) -> Self {
        let mut starts = vec![0];
        starts.extend(
            text.bytes()
                .enumerate()
                .filter(|&(_, b)| b == b'\n')
                .map(|(i, _)| to_u32(i + 1)),
        );
        Self { text, starts }
    }

    /// The position of a byte offset. Offsets past the end clamp to the end,
    /// and offsets inside a multi-byte char round down to its start.
    pub fn pos(&self, offset: usize) -> Pos {
        let mut offset = offset.min(self.text.len());
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        let line_ix = self
            .starts
            .partition_point(|&s| s as usize <= offset)
            .saturating_sub(1);
        let line_start = self.starts.get(line_ix).copied().unwrap_or(0) as usize;
        let col = self
            .text
            .get(line_start..offset)
            .map_or(0, |s| s.chars().count());
        Pos {
            line: to_u32(line_ix + 1),
            col: to_u32(col + 1),
        }
    }

    pub fn span(&self, range: Range<usize>) -> Span {
        let a = self.pos(range.start);
        let b = self.pos(range.end);
        Span {
            start: to_u32(range.start.min(self.text.len())),
            end: to_u32(range.end.min(self.text.len())),
            line: a.line,
            col: a.col,
            end_line: b.line,
            end_col: b.col,
        }
    }

    /// The byte offset of a position. Lines and columns past the end clamp.
    pub fn offset(&self, pos: Pos) -> usize {
        let ix = (pos.line.max(1) - 1) as usize;
        let Some(&start) = self.starts.get(ix) else {
            return self.text.len();
        };
        let start = start as usize;
        let line = self.text.get(start..).unwrap_or("");
        let line = line.split('\n').next().unwrap_or("");
        let col = (pos.col.max(1) - 1) as usize;
        start + line.char_indices().nth(col).map_or(line.len(), |(i, _)| i)
    }

    pub fn line_count(&self) -> usize {
        self.starts.len()
    }
}

fn to_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(line: u32, col: u32) -> Pos {
        Pos { line, col }
    }

    #[test]
    fn first_char_is_line_1_col_1() {
        assert_eq!(LineIndex::new("abc").pos(0), p(1, 1));
        assert_eq!(LineIndex::new("").pos(0), p(1, 1));
    }

    #[test]
    fn lines_are_split_on_newline() {
        let ix = LineIndex::new("ab\ncd\n");
        assert_eq!(ix.pos(3), p(2, 1));
        assert_eq!(ix.pos(4), p(2, 2));
        assert_eq!(ix.pos(6), p(3, 1));
    }

    #[test]
    fn columns_count_chars_not_bytes() {
        // "€" is 3 bytes and "·" is 2, but each is one column.
        let text = "€ · X";
        let x = text.find('X').unwrap();
        assert_eq!(LineIndex::new(text).pos(x), p(1, 5));
    }

    #[test]
    fn crlf_keeps_lines_right() {
        let ix = LineIndex::new("a\r\nb");
        assert_eq!(ix.pos(3), p(2, 1));
    }

    #[test]
    fn bad_offsets_never_panic() {
        let text = "a€b";
        let ix = LineIndex::new(text);
        assert_eq!(ix.pos(2), p(1, 2)); // inside "€" rounds down
        assert_eq!(ix.pos(999), p(1, 4)); // past the end clamps
    }

    #[test]
    fn shopfront_clash_position() {
        // format-spec §11.3: link-like issues point at the value.
        let line = "  - Clashes: REFERRAL-2";
        let text = format!("{}{line}\n", "x\n".repeat(26));
        let at = text.find("REFERRAL-2").unwrap();
        assert_eq!(LineIndex::new(&text).pos(at), p(27, 14));
    }
}
