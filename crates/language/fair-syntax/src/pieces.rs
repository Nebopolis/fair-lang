//! A text of the language as what it writes, without how it is spaced.

use crate::token::{ESCAPE, TEXT_QUOTE};

/// The words, the quoted texts and the marks of `text`, in order. A quoted
/// text is one piece as written, so its blanks are part of it; the blanks
/// between pieces are not.
pub fn pieces(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        rest = rest.trim_start();
        let first = rest.chars().next()?;
        let end = if first == TEXT_QUOTE {
            quoted(rest)
        } else if is_word(first) {
            rest.find(|at| !is_word(at)).unwrap_or(rest.len())
        } else {
            first.len_utf8()
        };
        let (piece, after) = rest.split_at(end);
        rest = after;
        Some(piece)
    })
}

fn is_word(at: char) -> bool {
    at.is_alphanumeric() || at == '_'
}

/// Where the quoted text that `text` starts with ends, the whole of `text`
/// where nothing closes it.
fn quoted(text: &str) -> usize {
    let mut chars = text.char_indices().skip(1);
    while let Some((at, c)) = chars.next() {
        if c == ESCAPE {
            chars.next();
        } else if c == TEXT_QUOTE {
            return at.saturating_add(c.len_utf8());
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::pieces;

    #[test]
    fn a_quoted_text_keeps_its_blanks_and_a_line_does_not() {
        let read = |text| pieces(text).collect::<Vec<_>>();
        assert_eq!(
            read("fn f(a_1: text)\n  = a_1 ++ \" - \\\" x\" "),
            [
                "fn",
                "f",
                "(",
                "a_1",
                ":",
                "text",
                ")",
                "=",
                "a_1",
                "+",
                "+",
                "\" - \\\" x\""
            ]
        );
        assert_eq!(read("a = \"b c"), ["a", "=", "\"b c"]);
        assert_eq!(read(" \n"), [""; 0]);
    }
}
