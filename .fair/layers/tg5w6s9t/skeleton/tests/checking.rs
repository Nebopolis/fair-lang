//! A check is the same however its goals are decided: one after another, side
//! by side, in any order, or some of them by the check itself. A check of one
//! node or folder finds there what the whole check does.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::cell::Cell;
use std::num::{NonZeroU64, NonZeroUsize};

use fair_base::DesignFile;
use fair_edit::DesignTexts as _;
use fair_form::Format as _;
use fair_lang::{
    Declarations, Design, DesignFiles, DesignText, EachBelow, ProverLimits, Std, fixture,
};
use fair_os::side_by_side;

/// Small designs of every form of rule, each under a line of its name.
const FORMS: &str = include_str!("settles/forms.txt");

/// The solver's work for one goal: less than a check has, so the designs are
/// asked quickly.
const WORK: NonZeroU64 = NonZeroU64::new(2_000_000).expect("some work");

thread_local! {
    /// How many goals this test's checks were asked to run.
    static ASKED: Cell<usize> = const { Cell::new(0) };
}

fn four_at_once(count: usize, one: &(dyn Fn(usize) + Sync)) {
    todo!()
}

fn from_the_last(count: usize, one: &(dyn Fn(usize) + Sync)) {
    todo!()
}

fn every_other(count: usize, one: &(dyn Fn(usize) + Sync)) {
    todo!()
}

fn std_loaded() -> Std {
    todo!()
}

fn load(std: &Std, files: &[(&str, &str)]) -> Design {
    todo!()
}

/// Holds the check of each design whose name starts with one of `names`, its
/// goals run by `each`, to the one that runs them one after another.
fn is_the_same(names: &[&str], limits: ProverLimits, each: EachBelow) {
    todo!()
}

#[test]
fn goals_decided_side_by_side_make_the_same_check() {
    todo!()
}

#[test]
fn goals_decided_from_the_last_to_the_first_make_the_same_check() {
    todo!()
}

#[test]
fn a_check_decides_the_goals_its_caller_leaves_out() {
    todo!()
}

/// A rule of an effect that no goal about it breaks: the calls of two
/// providers elsewhere leave it undecided, and a rule beside them breaks.
const CALLED: [(&str, &str); 3] = [
    (
        "shared/shared.fair",
        "# fair\npub record ticket { fee: int }\npub fn heavy(t: ticket) → bool\n\
         pub effect set_zero(t: ticket) writes t.fee\n  rule r_zero must then t'.fee = 0\n\
         pub effect need_zero(t: ticket) reads t.fee\n  rule r_need must then t.fee = 0\n\
         pub effect inner(t: ticket) writes t.fee\n  \
           rule r_inner must when heavy(t) then t'.fee = t.fee + 1\n\
         pub effect outer(t: ticket) writes t.fee do inner(t)\n\
         pub interface Desk\n  op Take(ticket) writes input.fee\n",
    ),
    (
        "one/one.fair",
        "# fair\nuse shared { Desk, need_zero, outer, set_zero }\nrecord D1 {}\n  provides Desk\n    \
         op Take writes input.fee do set_zero(input), outer(input), need_zero(input)\n",
    ),
    (
        "two/two.fair",
        "# fair\nconst few: int = 2\nfn twice(n: int) → int = n + n\n\
         rule r_more must then ∀ n ∈ int · twice(n) > few\nrule r_few must then few = 2\n",
    ),
];

/// A file that does not read, which may hold what bears on any part.
const UNREAD: (&str, &str) = ("bad/bad.fair", "# fair\nconst broken: int = = 2\n");

#[test]
fn a_check_of_one_place_finds_there_what_the_whole_check_does() {
    todo!()
}
