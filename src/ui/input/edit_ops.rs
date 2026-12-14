//! Operaciones compartidas de grafemas, selección y conversión UTF-16.
use super::{Editor, Range};
use unicode_segmentation::UnicodeSegmentation;

pub(super) fn previous_boundary(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .rev()
        .find_map(|(idx, _)| (idx < offset).then_some(idx))
        .unwrap_or(0)
}

pub(super) fn next_boundary(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .find_map(|(idx, _)| (idx > offset).then_some(idx))
        .unwrap_or(text.len())
}

// Shift mantiene fijo el extremo donde empezó la selección.
pub(super) fn extend_selection(
    range: &Range<usize>,
    reversed: bool,
    offset: usize,
) -> (Range<usize>, bool) {
    let anchor = if reversed { range.end } else { range.start };
    (anchor.min(offset)..anchor.max(offset), offset < anchor)
}

impl<const MULTI: bool> Editor<MULTI> {
    pub(super) fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;

        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }

        utf8_offset
    }

    pub(super) fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;

        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }

        utf16_offset
    }

    pub(super) fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    pub(super) fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }
}

pub(super) fn prefix(text: &str, n: usize) -> &str {
    text.grapheme_indices(true)
        .nth(n)
        .map_or(text, |(i, _)| &text[..i])
}
impl<const MULTI: bool> Editor<MULTI> {
    pub(super) fn limited<'a>(&self, range: &Range<usize>, text: &'a str) -> &'a str {
        let Some(limit) = self.limit else { return text };
        let before = &self.content[..range.start];
        let after = &self.content[range.end..];
        insertion(before, text, after, limit)
    }
}

// Una marca combinante o un emoji unido pueden ocupar la última plaza junto
// con el grafema vecino. Se prueban también los dos extremos de la inserción.
fn insertion<'a>(before: &str, text: &'a str, after: &str, limit: usize) -> &'a str {
    let occupied = before.graphemes(true).count() + after.graphemes(true).count();
    let free = limit.saturating_sub(occupied);
    let mut candidate = prefix(text, free.saturating_add(2));
    while !candidate.is_empty() {
        let joined = format!("{before}{candidate}{after}");
        if joined.graphemes(true).count() <= limit {
            return candidate;
        }
        candidate = &candidate[..previous_boundary(candidate, candidate.len())];
    }
    ""
}

#[cfg(test)]
mod tests {
    use super::{insertion, prefix};
    #[test]
    fn limit_keeps_graphemes() {
        assert_eq!(prefix("á👩‍💻文", 2), "á👩‍💻");
        assert_eq!(insertion("x", "👩‍💻文", "z", 3), "👩‍💻");
        assert_eq!(insertion("a", "\u{301}b", "", 1), "\u{301}");
        assert_eq!(insertion("", "abc", "", 0), "");
        assert_eq!(insertion("ab", "c", "d", 3), "");
    }
}
