//! The lexer at its boundary: text in, lines of tokens out.

use fair_base::Name;
use fair_lang_base::{Diags, FileId, Rational, Span, is_whole_decimal};
use strum::VariantArray as _;

use crate::lex::{LexLine, Lexed, LogicalLine};
use crate::token::{OpenClass, Tok, TokClass, Token};
use crate::{Comment, Kw, Punct, Spelled, Word};

fn read(text: &str) -> Lexed {
    todo!()
}

/// Each line of `lexed` as what is written on it, none for a blank one.
fn written(lexed: &Lexed) -> Vec<Option<&LogicalLine>> {
    todo!()
}

/// The tokens of a text of one line.
fn tokens(text: &str) -> Vec<Tok> {
    todo!()
}

#[test]
fn every_mark_and_keyword_reads_as_itself() {
    todo!()
}

#[test]
fn a_quoted_name_is_the_name_a_bare_one_is_and_prints_back() {
    todo!()
}

#[test]
fn a_number_is_exact_with_its_unit() {
    todo!()
}

#[test]
fn a_text_is_unescaped() {
    todo!()
}

#[test]
fn what_does_not_read_is_one_bad_token_and_the_rest_still_reads() {
    todo!()
}

#[test]
fn lines_carry_depth_spans_and_comments() {
    todo!()
}

#[test]
fn a_line_goes_on_while_a_bracket_is_open_and_an_unclosed_one_costs_one_line() {
    todo!()
}

#[test]
fn adjacent_tokens_that_read_as_another_token_are_found() {
    todo!()
}
