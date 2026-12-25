//! LANGUAGE.md lists std's names as std declares them, cites no std
//! module or name std lacks, and every `.fair` snippet in the plugin's
//! skills parses under the current grammar.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use std::collections::BTreeMap;
use std::path::Path;

use fair_base::{DesignFile, DesignPath, Name};
use fair_form::Whole;
use fair_lang::{Design, Std, StdModuleNames, TopicWord};
use fair_os::Disk;

const START: &str = "<!-- std's names, as `design reference std` prints them -->\n";
const END: &str = "<!-- end of std's names -->";

/// The text of the reference or the skill at `path`, which the test compares with std.
fn text(path: &Path) -> String {
    todo!()
}

/// Std loaded over the language's test kinds.
fn loaded() -> fair_lang::Std {
    todo!()
}

/// Whether `module` declares `name` at its top.
fn declares(module: &StdModuleNames, name: &Name) -> bool {
    todo!()
}

#[test]
fn the_language_lists_std_as_std_declares_it_and_cites_only_what_std_has() {
    todo!()
}

#[test]
fn the_writing_skill_cites_only_modules_and_names_std_has() {
    todo!()
}

#[test]
fn every_skill_fair_snippet_parses_and_primed_call_is_rejected() {
    todo!()
}

/// Extracts Markdown inline code spans outside fenced code blocks, preserving
/// single backticks inside double-backtick spans.
fn inline_code_spans(markdown: &str) -> Vec<String> {
    todo!()
}

/// Extracts fenced `.fair` code blocks (either labeled `fair` or starting with `# fair`).
fn fenced_fair_blocks(markdown: &str) -> Vec<String> {
    todo!()
}

/// Checks every `.fair` snippet in `markdown` with `fair_lang::Design::load`,
/// returning `(checked_count, failure_messages)`.
fn check_skill_snippets(std: &Std, markdown: &str) -> (usize, Vec<String>) {
    todo!()
}

/// Parses `source` as a single `.fair` design file and returns the first syntax
/// or form diagnostic (`parse.*` or `types.form`) if any line failed.
fn parse_error(std: &Std, source: &str) -> Option<String> {
    todo!()
}

/// Replaces documentation ellipsis placeholders (`...`) outside string literals
/// with a valid identifier (`placeholder`) so the rest of the snippet is parsed
/// by the real `.fair` grammar.
fn replace_doc_ellipses(snippet: &str) -> String {
    todo!()
}

/// Whether `s` is CLI, shell, MCP tool, TOML, or diagnostic inline code rather
/// than a `.fair` snippet.
fn is_non_fair_code(s: &str) -> bool {
    todo!()
}

/// Returns a complete `# fair` file wrapping `span` when `span` is a `.fair`
/// rule, expression, declaration, attribute, or clause snippet; returns `None`
/// for non-`.fair` inline code (CLI commands, file paths, tool names, etc.).
fn wrap_fair_snippet(span: &str) -> Option<String> {
    todo!()
}

/// Whether `s` contains a `.fair` prime `'` (after an identifier or `)`, not an
/// English contraction or possessive like `job's`).
fn has_fair_prime(s: &str) -> bool {
    todo!()
}

/// Wraps machine header/transition, contract, type, and field fragments.
fn wrap_fragment(norm: &str) -> Option<String> {
    todo!()
}
