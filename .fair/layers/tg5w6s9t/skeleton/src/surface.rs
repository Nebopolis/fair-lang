//! Deterministic read-only derived `surface` projection of a [`Design`].
//!
//! Projects a design's `.fair` files into a compact finite-profile surface view:
//! folders, components, interfaces, ops, flows, holds, machines with transition
//! heads, record/enum shapes, function/effect signatures, and one-line rule
//! headers, while stripping `use` wiring, function bodies, and transition step
//! bodies.

use std::fmt::Write as _;

use fair_edit::{DesignTexts as _, TextOfDesign as _};

use crate::Design;

/// Leading keyword of a trimmed `.fair` declaration line (ignoring optional `pub `).
fn head_keyword(trimmed: &str) -> &str {
    todo!()
}

/// Strips top-level inline `= <body>` from a `fn` or `const` signature line while
/// preserving `=` inside parenthesized parameter refinements or string literals.
fn fn_signature(line: &str) -> &str {
    todo!()
}

/// Net change in unquoted parenthesis nesting (`(` minus `)`) on a line.
fn paren_delta(line: &str) -> i32 {
    todo!()
}

/// What top-level block the projector is currently scanning inside a `.fair` file.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TopBlock {
    Other,
    Component,
    Interface,
    Record,
    Enum,
    Machine,
    FnOrEffect,
    Skip,
}

impl Design {
    /// Projects this design deterministically into a compact read-only `surface` view.
    ///
    /// Keeps folder headers, components, interfaces and ops, flows, holds,
    /// machines with transition heads, record/enum shapes, function/effect
    /// signatures, constants, and one-line rule headers. Strips `use` imports,
    /// function and transition bodies, and comments.
    #[must_use]
    pub fn project_surface(&self) -> String {
        todo!()
    }
}

/// Stateful line-by-line surface projector for one `.fair` file.
struct FileProjector {
    body: String,
    pending_sig: Option<(String, i32)>,
    skip_paren_depth: i32,
    block: TopBlock,
}

impl FileProjector {
    fn new() -> Self {
        todo!()
    }

    fn push_line(&mut self, raw: &str) {
        todo!()
    }

    fn advance_multiline(&mut self, trimmed: &str) -> bool {
        todo!()
    }

    fn push_top(&mut self, trimmed: &str) {
        todo!()
    }
}

/// Appends the projected surface of one `.fair` file to `out`.
fn project_file(path: &str, text: &str, out: &mut String) {
    todo!()
}

fn classify_top(kw: &str) -> TopBlock {
    todo!()
}

fn keep_child(block: TopBlock, indent: usize, trimmed: &str, kw: &str) -> bool {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::project_file;

    #[test]
    fn closes_multiline_records_and_strips_multiline_const_bodies() {
        todo!()
    }

    #[test]
    fn preserves_refinement_equals_and_strips_transition_do() {
        todo!()
    }
}
