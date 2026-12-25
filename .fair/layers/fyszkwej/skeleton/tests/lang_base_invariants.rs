//! Integration tests for `fair-lang-base` invariants.

use std::error::Error;
use std::num::NonZeroU128;

use fair_base::{Codes, Decimal, Digits, OutOfRange, Severity};
use fair_lang_base::{
    Arena, Diag, Diags, FileId, MapAll, MapParts, MapVar, Message, NumError, Rational, Reported,
    Span, error_code, gcd, is_whole_decimal,
};

type TestResult = Result<(), Box<dyn Error>>;

#[derive(Clone, Copy, Debug, Codes)]
#[codes(word = "test")]
enum Code {
    /// A test warning.
    #[codes(code = "warn", severity = Warning)]
    Warn,
    /// A test error.
    #[codes(code = "err", severity = Error)]
    Err,
}

#[test]
fn file_id_span_and_arena_invariants() {
    todo!()
}

#[test]
#[should_panic(expected = "arena id space exhausted")]
fn arena_alloc_refuses_overflowing_id_space() {
    todo!()
}

#[test]
fn rational_arithmetic_and_num_error_invariants() -> TestResult {
    todo!()
}

#[derive(Clone, Debug, PartialEq, Eq, MapParts)]
struct Versioned<V> {
    tag: u8,
    value: V,
}

struct Doubled;

impl MapVar<i32, i64> for Doubled {
    type Err = std::convert::Infallible;

    fn var(&mut self, value: &i32) -> Result<i64, Self::Err> {
        todo!()
    }
}

#[test]
fn diagnostics_error_code_and_map_parts_invariants() {
    todo!()
}
