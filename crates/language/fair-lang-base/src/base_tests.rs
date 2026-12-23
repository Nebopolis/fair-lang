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
    Digits::read(text).expect("a run of digits")
}

fn written(whole: &str, fraction: Option<&str>, exponent: Option<&str>) -> Decimal {
    let fraction = fraction.map(|f| digits(f).expect("digits that fit"));
    let exponent = exponent.map(|e| (Sign::Minus, digits(e).expect("digits that fit")));
    Decimal::written(digits(whole).expect("digits that fit"), fraction, exponent)
        .expect("a number that fits")
}

fn ratio(n: i128, d: i128) -> Rational {
    Rational::of(n, d).expect("a ratio")
}

#[test]
fn a_literal_keeps_its_form_and_converts_exactly() {
    let half = written("0", Some("50"), None);
    assert!(!is_whole_decimal(half));
    assert_eq!(Rational::try_from(half), Ok(ratio(1, 2)));

    let small = written("2", Some("5"), Some("3"));
    assert!(!is_whole_decimal(small));
    assert_eq!(Rational::try_from(small), Ok(ratio(1, 400)));

    assert!(is_whole_decimal(written("7", None, None)));
}

#[test]
fn the_greatest_float_is_a_number_out_of_the_computed_range() {
    let max = Decimal::written(
        digits("1").expect("a digit"),
        Some(digits("7976931348623157").expect("digits")),
        Some((Sign::Plus, digits("308").expect("digits"))),
    )
    .expect("a number that fits");
    assert_eq!(max.to_string(), "1.7976931348623157e308");
    assert_eq!(Rational::try_from(max), Err(OutOfRange));
}

#[test]
fn arithmetic_is_exact_and_overflow_is_an_error() {
    let (third, half) = (ratio(1, 3), ratio(2, 4));
    assert_eq!(third.checked_add(half), Ok(ratio(5, 6)));
    assert_eq!(third.checked_sub(half), Ok(ratio(-1, 6)));
    assert_eq!(third.checked_mul(half), Ok(ratio(1, 6)));
    assert_eq!(third.checked_div(half), Ok(ratio(2, 3)));
    assert_eq!((ratio(-7, 2).floor(), ratio(-7, 2).ceil()), (-4, -3));
    assert_eq!(ratio(6, -3).as_int(), Some(-2));

    let (tiny, huge) = (ratio(1, 1 << 70), ratio(1 << 70, 3));
    assert_eq!(tiny.checked_sub(tiny), Ok(Rational::from(0)));
    assert_eq!(tiny.checked_add(tiny), Ok(ratio(1, 1 << 69)));
    assert_eq!(tiny.checked_mul(huge), Ok(third));
    assert_eq!(huge.checked_div(huge), Ok(Rational::from(1)));

    let most = Rational::from(i128::MAX);
    assert_eq!(most.checked_add(Rational::from(1)), Err(OutOfRange));
    assert_eq!(most.checked_mul(most), Err(OutOfRange));
    assert_eq!(Rational::from(i128::MIN).checked_neg(), Err(OutOfRange));
    assert_eq!(
        third.checked_div(Rational::from(0)),
        Err(NumError::DIVIDE_BY_ZERO)
    );
}

#[test]
fn order_is_by_value_where_a_cross_product_would_overflow() {
    let (a, b) = (
        ratio(i128::MAX, i128::MAX - 1),
        ratio(i128::MAX - 1, i128::MAX - 2),
    );
    assert_eq!(a.cmp(&b), Ordering::Less);
    assert_eq!(b.cmp(&a), Ordering::Greater);
    assert!(ratio(-1, 2) < ratio(-1, 3));
    assert!(Rational::from(i128::MIN) < ratio(1, i128::MAX));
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
    let at = |offset| Span::point(FileId::of_design(0), offset);
    let syntax = error_code!(TestCode::Syntax);
    let late = Reported::new(syntax, at(9), "kept".into());
    let early = Diag::new(TestCode::Undecided, at(3), "kept too".into());
    let dropped = Reported::new(syntax, at(1), "an arm not taken".into());
    assert!(!Diags::of(&dropped).clean());
    drop(dropped);

    let mut nodes = Arena::new();
    nodes.alloc(Err(late.clone()));
    nodes.alloc(Ok(Some(early)));
    let tree = (nodes, vec![late]);

    let shown: Vec<_> = Diags::of(&tree)
        .into_iter()
        .map(|d| (d.severity().to_string(), d.code().to_string(), d.at()))
        .collect();
    assert_eq!(
        shown,
        [
            ("warning".to_owned(), "test.undecided".to_owned(), at(3)),
            ("error".to_owned(), "test.syntax".to_owned(), at(9)),
        ]
    );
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
    let at = |offset| Span::point(FileId::of_design(0), offset);
    let error = |offset| Reported::new(error_code!(TestCode::Syntax), at(offset), "kept".into());
    let leaf = |offset| LeafNote {
        at: at(offset),
        read: Err(error(offset)),
    };
    let tree = Tree(
        vec![
            Node::Empty,
            Node::Pair(leaf(1), Some(error(2))),
            Node::Named {
                head: Box::new(Node::Pair(leaf(3), None)),
                note: Diag::new(TestCode::Undecided, at(4), "kept".into()),
            },
        ],
        Mark,
        leaf(5),
    );

    let shown: Vec<_> = Diags::of(&tree).into_iter().map(Diag::at).collect();
    assert_eq!(shown, [at(1), at(2), at(3), at(4), at(5)]);
}

#[test]
fn map_parts_carries_a_versioned_form_to_its_viewed_handles() {
    trait Version {
        type Child;
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct KeptId(usize);

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Kept;
    impl Version for Kept {
        type Child = KeptId;
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Ref<'a>(&'a [u32], KeptId);

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Viewed<'a>(&'a ());
    impl<'a> Version for Viewed<'a> {
        type Child = Ref<'a>;
    }

    struct View<'a>(&'a [u32]);

    impl Parts<KeptId> for KeptId {
        fn parts(&self, each: &mut dyn FnMut(KeptId)) {
            each(*self);
        }
    }

    impl<'a> MapParts<Viewed<'a>, View<'a>, Infallible> for KeptId {
        type Out = Ref<'a>;

        fn try_map_parts(&self, by: &mut View<'a>) -> Result<Ref<'a>, Infallible> {
            Ok(Ref(by.0, *self))
        }
    }

    #[derive(Debug, PartialEq, Eq, Parts, MapParts)]
    enum SampleForm<V: Version> {
        Leaf(u32),
        Join(Box<[V::Child]>),
    }

    let items = [10_u32, 20];
    assert_eq!(
        SampleForm::<Kept>::Leaf(7).map_parts(&mut View(&items)),
        SampleForm::<Viewed<'_>>::Leaf(7)
    );
    let kept = SampleForm::<Kept>::Join(Box::new([KeptId(0), KeptId(1)]));
    assert_eq!(kept.all_parts(), vec![KeptId(0), KeptId(1)]);

    let viewed: SampleForm<Viewed<'_>> = kept.map_parts(&mut View(&items));
    assert_eq!(
        viewed,
        SampleForm::Join(Box::new([Ref(&items, KeptId(0)), Ref(&items, KeptId(1))]))
    );
}
