//! A whole design file at the boundary of the language: text in, a tree
//! of typed nodes, the one text out.

use fair_base::{FolderPath, Name};
use fair_lang_base::{Diags, FileId, Id};

use crate::forms::seal::Named as _;
use crate::forms::{DeclIs, Marked, TopLine};
use crate::tree::Holds;
use crate::{Decl, Error, File, Language, Line, Member, NodeRef, PutAt, Slot, Spot, Top, TopRun};

fn language() -> Language {
    todo!()
}

fn read(text: &str) -> File {
    todo!()
}

/// The errors of `file`, each as the line of `text` it is at and its text.
fn errors(file: &File, text: &str) -> Vec<(usize, String)> {
    todo!()
}

/// `GRAMMAR.txt` is written by `cargo run -p fair-syntax --example file --
/// --grammar fair-syntax/GRAMMAR.txt`, run in `crates/language`.
#[test]
fn the_reference_is_the_text_of_the_grammar_that_reads() {
    todo!()
}

const FORMS: &str = include_str!("forms.fair");

#[test]
fn a_file_of_every_form_reads_and_is_written_back_to_the_same_bytes() {
    todo!()
}

#[test]
fn text_that_is_not_in_its_one_form_is_written_in_it() {
    todo!()
}

#[test]
fn a_long_line_breaks_at_its_rows_and_a_comment_keeps_its_item() {
    todo!()
}

#[test]
fn an_enum_is_one_list_of_variants_however_it_is_laid_out() {
    todo!()
}

const FAULTS: &str = "\
# fair
use std.proto
  via unique
record job { key: job_key, held: int = 3 $ }
record pool { held: int most: int }
  via unique
enum state = idle | busy
      subset far = idle
  subset near = busy
const most: int = 3
  var stray: int
interface Jobs
  rule r_op must then true
  op Get(key) → page
fn first(l: list[T] → T?
  | [] → none
  | [@x, etc] → x
  via unique
fn both(a: int) = a
  | 1 → 2
record held {
  a: int, # a field holds the comment that ends its line
  b: int
  # no field holds this one
}
";

#[test]
fn each_fault_is_one_error_its_line_owns_and_the_rest_of_the_file_reads() {
    todo!()
}

#[test]
fn language_version_pragma_requires_exact_match() {
    todo!()
}

#[test]
fn one_bad_case_line_is_one_error_and_the_lines_around_it_read() {
    todo!()
}

#[test]
fn a_line_nested_or_as_long_as_no_line_is_read_is_one_error() {
    todo!()
}

/// The node of the outline of `file` that declares `name`.
fn node(file: &File, name: &str) -> NodeRef {
    todo!()
}

#[test]
fn a_draft_changes_the_tree_and_writes_its_one_text() {
    todo!()
}

#[test]
fn lines_taken_from_one_draft_go_into_another_with_their_comments() {
    todo!()
}

#[test]
fn a_files_body_moved_whole_keeps_its_last_comments() {
    todo!()
}

#[test]
fn map_literals_parse_and_format_idempotently_beside_sets_and_empty_braces() {
    todo!()
}

#[test]
fn multiline_map_literal_and_map_inside_record_format_idempotently() {
    todo!()
}
