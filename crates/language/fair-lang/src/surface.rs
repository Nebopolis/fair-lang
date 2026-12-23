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
    let rest = trimmed.strip_prefix("pub ").unwrap_or(trimmed);
    rest.split_whitespace().next().unwrap_or("")
}

/// Strips top-level inline `= <body>` from a `fn` or `const` signature line while
/// preserving `=` inside parenthesized parameter refinements or string literals.
fn fn_signature(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escaped = false;
    for (idx, &b) in bytes.iter().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_str {
            if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'(' | b'{' | b'[' => depth += 1,
            b')' | b'}' | b']' => depth -= 1,
            b' ' if depth == 0 && bytes[idx..].starts_with(b" = ") => {
                return line[..idx].trim_end();
            }
            _ => {}
        }
    }
    line.trim_end()
}

/// Net change in unquoted parenthesis nesting (`(` minus `)`) on a line.
fn paren_delta(line: &str) -> i32 {
    let mut delta = 0i32;
    let mut in_str = false;
    let mut escaped = false;
    for ch in line.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_str {
            if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '(' => delta += 1,
            ')' => delta -= 1,
            _ => {}
        }
    }
    delta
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
        let mut out = String::from("# derived surface view\n");
        for (file, text) in self.files().texts() {
            let Some(path) = file.as_fair() else {
                continue;
            };
            project_file(&path.to_string(), text.text(), &mut out);
        }
        out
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
        Self {
            body: String::new(),
            pending_sig: None,
            skip_paren_depth: 0,
            block: TopBlock::Other,
        }
    }

    fn push_line(&mut self, raw: &str) {
        let trimmed = raw.trim();
        if self.advance_multiline(trimmed) {
            return;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return;
        }

        let indent = raw.len() - raw.trim_start_matches(' ').len();
        if indent == 0 {
            self.push_top(trimmed);
            return;
        }
        let kw = head_keyword(trimmed);
        if keep_child(self.block, indent, trimmed, kw) {
            let pad = " ".repeat(indent);
            let display = if matches!(self.block, TopBlock::Enum) && trimmed.ends_with('{') {
                format!("{trimmed} ... }}")
            } else if matches!(self.block, TopBlock::Machine) {
                trimmed
                    .split(" do ")
                    .next()
                    .unwrap_or(trimmed)
                    .trim_end()
                    .to_owned()
            } else {
                trimmed.to_owned()
            };
            let _ = writeln!(self.body, "{pad}{display}");
        }
    }

    fn advance_multiline(&mut self, trimmed: &str) -> bool {
        if let Some((mut sig, depth)) = self.pending_sig.take() {
            let next_depth = depth + paren_delta(trimmed);
            if !trimmed.is_empty() {
                if !sig.ends_with('(') && !trimmed.starts_with(')') {
                    sig.push(' ');
                }
                sig.push_str(trimmed);
            }
            if next_depth <= 0 {
                let _ = writeln!(self.body, "{}", fn_signature(&sig));
            } else {
                self.pending_sig = Some((sig, next_depth));
            }
            return true;
        }
        if self.skip_paren_depth > 0 {
            self.skip_paren_depth += paren_delta(trimmed);
            return true;
        }
        false
    }

    fn push_top(&mut self, trimmed: &str) {
        if trimmed == "}" {
            if matches!(self.block, TopBlock::Record) {
                let _ = writeln!(self.body, "}}");
            }
            self.block = TopBlock::Other;
            return;
        }
        if trimmed == ")" {
            return;
        }
        let kw = head_keyword(trimmed);
        self.block = classify_top(kw);
        if matches!(self.block, TopBlock::Skip) {
            self.skip_paren_depth = paren_delta(trimmed).max(0);
            return;
        }
        if matches!(kw, "fn" | "effect") {
            let depth = paren_delta(trimmed);
            if depth > 0 {
                self.pending_sig = Some((trimmed.to_owned(), depth));
            } else {
                let _ = writeln!(self.body, "{}", fn_signature(trimmed));
            }
            return;
        }
        if kw == "const" && paren_delta(trimmed) > 0 {
            let _ = writeln!(self.body, "{}", fn_signature(trimmed));
            self.skip_paren_depth = paren_delta(trimmed);
            return;
        }
        if kw == "rule" && paren_delta(trimmed) > 0 {
            let head = trimmed.trim_end_matches('(').trim_end();
            let _ = writeln!(self.body, "{head}");
            self.skip_paren_depth = paren_delta(trimmed);
            return;
        }
        let _ = writeln!(self.body, "{}", trimmed.trim_end());
    }
}

/// Appends the projected surface of one `.fair` file to `out`.
fn project_file(path: &str, text: &str, out: &mut String) {
    let mut proj = FileProjector::new();
    for raw in text.lines() {
        proj.push_line(raw);
    }
    if !proj.body.is_empty() {
        let _ = writeln!(out, "\n--- {path} ---");
        out.push_str(&proj.body);
    }
}

fn classify_top(kw: &str) -> TopBlock {
    match kw {
        "component" => TopBlock::Component,
        "interface" => TopBlock::Interface,
        "record" => TopBlock::Record,
        "enum" => TopBlock::Enum,
        "machine" => TopBlock::Machine,
        "fn" | "effect" => TopBlock::FnOrEffect,
        "use" => TopBlock::Skip,
        _ => TopBlock::Other,
    }
}

fn keep_child(block: TopBlock, indent: usize, trimmed: &str, kw: &str) -> bool {
    if indent > 2 {
        return false;
    }
    match block {
        TopBlock::Component => matches!(kw, "via" | "var" | "provides"),
        TopBlock::Interface => matches!(kw, "op" | "includes"),
        TopBlock::Record => !trimmed.starts_with("via ") && trimmed != "}",
        TopBlock::Enum => trimmed.starts_with('|'),
        TopBlock::Machine => {
            trimmed.contains(" on ") && (trimmed.contains('→') || trimmed.contains("->"))
        }
        TopBlock::FnOrEffect | TopBlock::Skip => false,
        TopBlock::Other => matches!(kw, "via") && indent == 2,
    }
}

#[cfg(test)]
mod tests {
    use super::project_file;

    #[test]
    fn closes_multiline_records_and_strips_multiline_const_bodies() {
        let src = "# fair\npub const c: text? = (\n  match x | none → none\n)\npub record R {\n  a: int,\n  b: text\n}\n";
        let mut out = String::new();
        project_file("demo.fair", src, &mut out);
        assert!(
            out.contains("pub const c: text?\n"),
            "const body leaked:\n{out}"
        );
        assert!(!out.contains("match x"), "const body leaked:\n{out}");
        assert!(
            out.contains("pub record R {\n  a: int,\n  b: text\n}\n"),
            "record unclosed:\n{out}"
        );
    }

    #[test]
    fn preserves_refinement_equals_and_strips_transition_do() {
        let src = "\
# fair
pub fn f(x: (int where x = 0)) = x + 1
pub rule r_ok must then (
  true
)
machine m of c over S.phase on E initial a otherwise refuse
  a on go -> b do step_one
";
        let mut out = String::new();
        project_file("demo.fair", src, &mut out);
        assert!(
            out.contains("pub fn f(x: (int where x = 0))\n"),
            "fn refinement truncated:\n{out}"
        );
        assert!(
            out.contains("pub rule r_ok must then\n"),
            "multiline rule unbalanced:\n{out}"
        );
        assert!(
            out.contains("  a on go -> b\n"),
            "machine transition missing or kept do:\n{out}"
        );
    }
}
