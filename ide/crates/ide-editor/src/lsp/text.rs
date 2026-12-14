//! Byte offsets in a text and LSP positions: a zero-based line, and a column counted in UTF-16 code units (the protocol's
//! default encoding, which `sourcekit-lsp` uses).

use lsp_types::Position;

/// The position of a byte offset. An offset inside a character counts from that character's start; past the end is the
/// end.
pub fn position_of(text: &str, offset: usize) -> Position {
    let offset = offset.min(text.len());
    let start = text[..floor(text, offset)].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line = text[..start].bytes().filter(|b| *b == b'\n').count();
    let column: usize = text[start..floor(text, offset)].chars().map(char::len_utf16).sum();
    Position::new(line as u32, column as u32)
}

/// The byte offset of a position. A line past the end is the end; a column past the line's end is the line's end.
pub fn offset_of(text: &str, position: Position) -> usize {
    let mut start = 0;
    for _ in 0..position.line {
        match text[start..].find('\n') {
            Some(i) => start += i + 1,
            None => return text.len(),
        }
    }
    let end = text[start..].find('\n').map(|i| start + i).unwrap_or(text.len());
    let mut units = 0;
    for (i, c) in text[start..end].char_indices() {
        if units >= position.character as usize {
            return start + i;
        }
        units += c.len_utf16();
    }
    end
}

fn floor(text: &str, mut offset: usize) -> usize {
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_count_utf16_units() {
        let text = "let a = 1\nlet 😀 = \"é\"; x.\n";
        let dot = text.rfind('.').unwrap() + 1;
        let p = position_of(text, dot);
        // "let 😀 = \"é\"; x." : the emoji is two units, é one.
        assert_eq!(p, Position::new(1, 16));
        assert_eq!(offset_of(text, p), dot);
        assert_eq!(offset_of(text, Position::new(0, 99)), 9);
        assert_eq!(offset_of(text, Position::new(9, 0)), text.len());
        assert_eq!(position_of(text, 0), Position::new(0, 0));
        assert_eq!(position_of(text, text.len()), Position::new(2, 0));
    }
}
