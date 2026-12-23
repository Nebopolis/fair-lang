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
    let std0 = FileId::of_std(0);
    let std1 = std0.after();
    let des0 = FileId::of_design(0);
    let des1 = des0.after();
    assert!(std0.is_std() && std1.is_std());
    assert!(!des0.is_std() && !des1.is_std());
    assert!(std0 < std1 && std1 < des0 && des0 < des1);
    assert!(FileId::of_std(u32::MAX) < FileId::of_design(0));

    let normal = Span::between(des0, 3, 9);
    let swapped = Span::between(des0, 9, 3);
    assert_eq!(normal, swapped);
    assert_eq!(normal.file(), des0);
    assert_eq!((normal.start(), normal.end()), (3, 9));
    let pt = Span::point(des0, 5);
    assert_eq!((pt.start(), pt.end()), (5, 5));

    let mut base: Arena<&str> = Arena::new();
    let a = base.alloc("a");
    let b = base.alloc("b");
    assert_eq!((a.index(), b.index()), (0, 1));
    assert_eq!(base.next(), 2);
    assert!(base.holds(a) && base.holds(b));
    assert_eq!(*base.get(a), "a");
    *base.get_mut(b) = "B";
    assert_eq!(*base.get(b), "B");

    let mut upper: Arena<&str> = Arena::after(base.next());
    let c = upper.alloc("c");
    assert_eq!(c.index(), 2);
    assert!(!upper.holds(a) && !upper.holds(b) && upper.holds(c));
    assert!(!base.holds(c));
    let ids: Vec<usize> = upper.ids().map(fair_lang_base::Id::index).collect();
    assert_eq!(ids, vec![2]);
    let from_later: Vec<usize> = upper.ids_from(3).map(fair_lang_base::Id::index).collect();
    assert_eq!(from_later, Vec::<usize>::new());
}

#[test]
#[should_panic(expected = "arena id space exhausted")]
fn arena_alloc_refuses_overflowing_id_space() {
    let mut full: Arena<u8> = Arena::after(usize::MAX);
    let _ = full.alloc(1);
}

#[test]
fn rational_arithmetic_and_num_error_invariants() -> TestResult {
    let overflow = NumError::from(OutOfRange);
    assert!(!NumError::DIVIDE_BY_ZERO.out_of_range());
    assert!(overflow.out_of_range());

    assert_eq!(Rational::of(1, 0), Err(NumError::DIVIDE_BY_ZERO));
    assert_eq!(Rational::of(1, i128::MIN), Err(overflow));
    assert_eq!(Rational::of(i128::MIN, -1), Err(overflow));

    let neg = Rational::of(6, -8)?;
    assert_eq!((neg.numer(), neg.denom()), (-3, 4));
    assert_eq!(neg.to_string(), "-3/4");
    assert_eq!(neg.as_int(), None);
    assert_eq!(neg.floor(), -1);
    assert_eq!(neg.ceil(), 0);
    assert_eq!(neg.abs().map_err(NumError::from)?, Rational::of(3, 4)?);

    let zero = Rational::of(0, -9)?;
    assert_eq!((zero.numer(), zero.denom()), (0, 1));
    assert_eq!(zero.as_int(), Some(0));
    assert_eq!(zero.to_string(), "0");

    let half = Rational::of(1, 2)?;
    let third = Rational::of(1, 3)?;
    assert_eq!(
        half.checked_add(third).map_err(NumError::from)?,
        Rational::of(5, 6)?
    );
    assert_eq!(
        half.checked_sub(third).map_err(NumError::from)?,
        Rational::of(1, 6)?
    );
    assert_eq!(
        half.checked_mul(third).map_err(NumError::from)?,
        Rational::of(1, 6)?
    );
    assert_eq!(half.checked_div(third)?, Rational::of(3, 2)?);
    assert_eq!(half.checked_div(zero), Err(NumError::DIVIDE_BY_ZERO));
    assert_eq!(
        half.checked_neg().map_err(NumError::from)?,
        Rational::of(-1, 2)?
    );
    assert!(neg < zero && zero < third && third < half);

    let nz7 = NonZeroU128::new(7).ok_or("nonzero")?;
    let nz18 = NonZeroU128::new(18).ok_or("nonzero")?;
    let nz6 = NonZeroU128::new(6).ok_or("nonzero")?;
    assert_eq!(gcd(0, nz7), nz7);
    assert_eq!(gcd(12, nz18), nz6);

    let whole_dec = Decimal::written(
        Digits::read("42")
            .ok_or("digits")?
            .map_err(NumError::from)?,
        None,
        None,
    )
    .map_err(NumError::from)?;
    let frac_dec = Decimal::written(
        Digits::read("42")
            .ok_or("digits")?
            .map_err(NumError::from)?,
        Some(
            Digits::read("25")
                .ok_or("digits")?
                .map_err(NumError::from)?,
        ),
        None,
    )
    .map_err(NumError::from)?;
    assert!(is_whole_decimal(whole_dec));
    assert!(!is_whole_decimal(frac_dec));
    assert_eq!(
        Rational::try_from(frac_dec).map_err(NumError::from)?,
        Rational::of(169, 4)?
    );
    Ok(())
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
        Ok(i64::from(*value) * 2)
    }
}

#[test]
fn diagnostics_error_code_and_map_parts_invariants() {
    let at = Span::point(FileId::of_design(0), 4);
    let warn = Diag::new(Code::Warn, at, Message::from("note"));
    let err_code = error_code!(Code::Err);
    let reported = Reported::new(err_code, at, Message::from("failed"));
    let items = (warn.clone(), warn, reported);
    let diags = Diags::of(&items);
    assert!(!diags.clean());
    let collected: Vec<_> = diags.into_iter().collect();
    assert_eq!(collected.len(), 2);
    assert_eq!(collected[0].code().to_string(), "test.err");
    assert_eq!(collected[0].severity(), Severity::Error);
    assert_eq!(collected[1].code().to_string(), "test.warn");
    assert_eq!(collected[1].severity(), Severity::Warning);

    let only_warn = Diag::new(Code::Warn, at, Message::from("note"));
    assert!(Diags::of(&only_warn).clean());

    let form = Versioned {
        tag: 3,
        value: 9_i32,
    };
    let mapped = form.map_parts(&mut Doubled);
    assert_eq!(
        mapped,
        Versioned {
            tag: 3,
            value: 18_i64,
        }
    );
}
