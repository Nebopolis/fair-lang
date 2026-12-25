//! A text of the language as what it writes, without how it is spaced.

use crate::token::{ESCAPE, TEXT_QUOTE};

/// The words, the quoted texts and the marks of `text`, in order. A quoted
/// text is one piece as written, so its blanks are part of it; the blanks
/// between pieces are not.
pub fn pieces(text: &str) -> impl Iterator<Item = &str> {
    todo!()
}

fn is_word(at: char) -> bool {
    todo!()
}

/// Where the quoted text that `text` starts with ends, the whole of `text`
/// where nothing closes it.
fn quoted(text: &str) -> usize {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::pieces;

    #[test]
    fn a_quoted_text_keeps_its_blanks_and_a_line_does_not() {
        todo!()
    }
}
