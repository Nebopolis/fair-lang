//! The names of the methods the foundation's derives write: one rule, which
//! `fair-derive` writes each method by and the code reader reads it back by,
//! so the reader names what the derive writes. `fair-base` exports it.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

use heck::ToSnakeCase;

/// The keywords of the 2024 edition, strict and reserved, which no plain
/// name may be and some no raw name may be.
pub const RUST_KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
    "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof",
    "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// The method a derive writes for the item `name`, such as a variant or a
/// trait of facts' `const`: its name in snake case, with `_` after one that
/// is a keyword.
#[must_use]
pub fn derived_method(name: &str) -> String {
    let snake = name.to_snake_case();
    if RUST_KEYWORDS.contains(&snake.as_str()) {
        format!("{snake}_")
    } else {
        snake
    }
}

#[cfg(test)]
mod tests {
    use super::derived_method;

    #[test]
    fn a_const_is_snake_cased_and_a_keyword_takes_an_underscore() {
        assert_eq!(derived_method("OF_THE_FILES"), "of_the_files");
        assert_eq!(derived_method("NotFound"), "not_found");
        assert_eq!(derived_method("TYPE"), "type_");
    }
}
