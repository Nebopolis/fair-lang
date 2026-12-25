//! The crate's promises, at its public interface.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::cmp::Ordering;
use std::convert::Infallible;

use fair_base::{Codes, Decimal, Digits, Name, OutOfRange, Parts, Sign};
use fair_lang_base::{
    Arena, Diag, Diagnosed, Diags, FileId, MapAll as _, MapParts, NumError, Rational, Reported,
    Span, error_code, is_whole_decimal,
};

fn digits(text: &str) -> Result<Digits, OutOfRange> {
    todo!()
}

fn written(whole: &str, fraction: Option<&str>, exponent: Option<&str>) -> Decimal {
    todo!()
}

fn ratio(n: i128, d: i128) -> Rational {
    todo!()
}

#[test]
fn a_literal_keeps_its_form_and_converts_exactly() {
    todo!()
}

#[test]
fn the_greatest_float_is_a_number_out_of_the_computed_range() {
    todo!()
}

#[test]
fn arithmetic_is_exact_and_overflow_is_an_error() {
    todo!()
}

#[test]
fn order_is_by_value_where_a_cross_product_would_overflow() {
    todo!()
}

#[derive(Clone, Copy, Debug, Codes)]
#[codes(word = "test")]
enum TestCode {
    /// A line that does not read.
    #[codes(code = "syntax", severity = Error)]
    Syntax,
    /// A rule not decided.
    #[codes(code = "undecided", severity = Warning)]
    Undecided,
}

#[test]
fn what_is_shown_is_what_the_kept_value_holds_each_once_in_source_order() {
    todo!()
}

#[derive(Diagnosed)]
struct Mark;

#[derive(Diagnosed)]
struct LeafNote {
    at: Span,
    read: Result<Name, Reported>,
}

#[derive(Diagnosed)]
enum Node<T> {
    Empty,
    Pair(T, Option<Reported>),
    Named { head: Box<Node<T>>, note: Diag },
}

#[derive(Diagnosed)]
struct Tree<T>(Vec<Node<T>>, Mark, T);

#[test]
fn a_derived_fold_shows_the_diagnostic_in_every_field_of_every_shape() {
    todo!()
}

#[test]
fn map_parts_carries_a_versioned_form_to_its_viewed_handles() {
    todo!()
}
