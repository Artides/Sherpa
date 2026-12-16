//! From a line and a character column to a full [`Pos`]: byte offset, and columns in Unicode scalar
//! values and in UTF-16 code units.

use sherpa_base::Pos;

/// The start of every line of a text, to turn line-and-column positions into byte offsets.
#[derive(Debug, Clone)]
pub struct LineIndex<'t> {
    text: &'t str,
    starts: Vec<usize>,
}

impl<'t> LineIndex<'t> {
    /// Indexes `text`. Lines end at `\n`; a `\r` before it belongs to the line.
    #[must_use]
    pub fn new(text: &'t str) -> Self {
        let starts = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        Self { text, starts }
    }

    /// The position at 1-based `line` and 0-based `column` counted in characters. A column past the end
    /// of the line is clamped to the end of the line; a line past the end, to the end of the text.
    #[must_use]
    pub fn pos(&self, line: usize, column: usize) -> Pos {
        let Some(&start) = self.starts.get(line.saturating_sub(1)) else {
            return self.end();
        };
        let line_text = &self.text[start..];
        let line_text = line_text.split_inclusive('\n').next().unwrap_or("");
        let mut byte = start;
        let mut utf16 = 0;
        for (taken, c) in line_text.chars().enumerate() {
            if taken == column || c == '\n' {
                break;
            }
            byte += c.len_utf8();
            utf16 += c.len_utf16();
        }
        let column = self.text[start..byte].chars().count();
        Pos {
            byte,
            line: line.max(1),
            column: column + 1,
            utf16: utf16 + 1,
        }
    }

    /// The position of byte offset `byte` (clamped to the text, moved back to a character boundary).
    #[must_use]
    pub fn at(&self, byte: usize) -> Pos {
        let mut byte = byte.min(self.text.len());
        while !self.text.is_char_boundary(byte) {
            byte -= 1;
        }
        let line = self.starts.partition_point(|&s| s <= byte);
        let start = self.starts[line - 1];
        let before = &self.text[start..byte];
        Pos {
            byte,
            line,
            column: before.chars().count() + 1,
            utf16: before.encode_utf16().count() + 1,
        }
    }

    /// The position just after the last character.
    #[must_use]
    pub fn end(&self) -> Pos {
        let last = self.starts.len();
        let start = self.starts[last - 1];
        let tail = &self.text[start..];
        Pos {
            byte: self.text.len(),
            line: last,
            column: tail.chars().count() + 1,
            utf16: tail.encode_utf16().count() + 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_bytes_scalars_and_utf16() {
        let text = "a: 1\ntitle: \"Prêts 😀 x\"\n";
        let index = LineIndex::new(text);
        let p = index.pos(2, 0);
        assert_eq!((p.byte, p.line, p.column, p.utf16), (5, 2, 1, 1));
        // The `x` after the emoji: 16 characters into line 2.
        let x = index.pos(2, 16);
        assert_eq!(&text[x.byte..=x.byte], "x");
        assert_eq!((x.column, x.utf16), (17, 18));
        let end = index.end();
        assert_eq!((end.byte, end.line, end.column), (text.len(), 3, 1));
    }
}
