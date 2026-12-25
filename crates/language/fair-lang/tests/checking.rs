//! A check is the same however its goals are decided: one after another, side
//! by side, in any order, or some of them by the check itself.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::num::{NonZeroU64, NonZeroUsize};

use fair_base::DesignFile;
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, ProverLimits, Std, fixture};
use fair_os::side_by_side;

/// Small designs of every form of rule, each under a line of its name.
const FORMS: &str = include_str!("settles/forms.txt");

/// The solver's work for one goal: less than a check has, so the designs are
/// asked quickly.
const WORK: NonZeroU64 = NonZeroU64::new(2_000_000).expect("some work");

/// How many goals a test decides at once.
const AT_ONCE: NonZeroUsize = NonZeroUsize::new(4).expect("some");

/// Holds the check of each design whose name starts with one of `names` to one
/// a caller makes in pieces: of so many goals, `decided` gives those the caller
/// decides, in the order it takes them.
fn is_the_same_in_pieces(
    names: &[&str],
    limits: ProverLimits,
    decided: impl Fn(usize) -> Vec<usize>,
) {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let load = |text: &str| {
        let file: DesignFile = "a.fair".parse().expect("a design file's path");
        let text = DesignText::read_bytes(text.as_bytes()).expect("a design file is text");
        Design::load(&std, [(file, text)].into_iter().collect())
    };
    let mut asked = 0;
    for form in FORMS.split("=== ").skip(1) {
        let (name, text) = form.split_once('\n').expect("a form has a name");
        if !names.iter().any(|one| name.starts_with(one)) {
            continue;
        }
        let text = format!("# fair\n{text}");
        let (whole, pieces) = (load(&text), load(&text));
        let checking = pieces.checking(limits);
        asked += checking.count();
        let each = decided(checking.count());
        let answers = side_by_side(&each, AT_ONCE, |nth| checking.answer(*nth));
        let in_pieces = checking.checked(answers.into_iter().flatten().collect());
        let at_once = whole.check_with_limits(None, Vec::new(), limits);
        assert_eq!(in_pieces.findings(), at_once.findings(), "{name}");
        assert_eq!(in_pieces.open(), at_once.open(), "{name}");
        if limits.is_default() {
            assert_eq!(pieces.ledger(), whole.ledger(), "{name}");
        }
    }
    assert!(asked > 0, "no form is named so, or none asks a goal");
}

#[test]
fn goals_decided_side_by_side_make_the_same_check() {
    let limits = ProverLimits::defaults();
    is_the_same_in_pieces(&["a", "i", "w"], limits, |count| (0..count).collect());
}

#[test]
fn goals_decided_from_the_last_to_the_first_make_the_same_check() {
    let limits = ProverLimits::defaults().with_work_budget(WORK);
    is_the_same_in_pieces(&["u", "v", "x"], limits, |count| (0..count).rev().collect());
}

#[test]
fn a_check_decides_the_goals_a_caller_leaves_out() {
    let limits = ProverLimits::defaults().with_work_budget(WORK);
    is_the_same_in_pieces(&["j", "k", "n"], limits, |count| {
        (0..count).step_by(2).collect()
    });
}
