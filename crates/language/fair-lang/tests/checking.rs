//! A check is the same however its goals are decided: one after another, side
//! by side, in any order, some of them by the check itself, or some of them by
//! a check of the design before a change. A check of one node or folder finds
//! there what the whole check does.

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
    ASKED.set(ASKED.get() + count);
    let each: Vec<usize> = (0..count).collect();
    let four = NonZeroUsize::new(4).expect("some");
    side_by_side(&each, four, |nth| one(*nth));
}

fn from_the_last(count: usize, one: &(dyn Fn(usize) + Sync)) {
    ASKED.set(ASKED.get() + count);
    (0..count).rev().for_each(one);
}

fn every_other(count: usize, one: &(dyn Fn(usize) + Sync)) {
    ASKED.set(ASKED.get() + count);
    (0..count).step_by(2).for_each(one);
}

fn std_loaded() -> Std {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    Std::load(&declarations).expect("std loads")
}

fn load(std: &Std, files: &[(&str, &str)]) -> Design {
    let read = |(file, text): &(&str, &str)| {
        let file: DesignFile = file.parse().expect("a design file's path");
        let text = DesignText::read_bytes(text.as_bytes()).expect("a design file is text");
        (file, text)
    };
    Design::load(std, files.iter().map(read).collect())
}

/// Holds the check of each design whose name starts with one of `names`, its
/// goals run by `each`, to the one that runs them one after another.
fn is_the_same(names: &[&str], limits: ProverLimits, each: EachBelow) {
    let std = std_loaded();
    let run = std.clone().deciding_by(each);
    ASKED.set(0);
    for form in FORMS.split("=== ").skip(1) {
        let (name, text) = form.split_once('\n').expect("a form has a name");
        if !names.iter().any(|one| name.starts_with(one)) {
            continue;
        }
        let text = format!("# fair\n{text}");
        let [by_each, in_turn] = [&run, &std].map(|std| load(std, &[("a.fair", &text)]));
        let [checked, whole] =
            [&by_each, &in_turn].map(|one| one.check_with_limits(None, Vec::new(), limits));
        assert_eq!(checked.findings(), whole.findings(), "{name}");
        assert_eq!(checked.open(), whole.open(), "{name}");
        if limits.is_default() {
            assert_eq!(by_each.ledger(), in_turn.ledger(), "{name}");
        }
    }
    assert!(ASKED.get() > 0, "no form is named so, or none asks a goal");
}

#[test]
fn goals_decided_side_by_side_make_the_same_check() {
    is_the_same(&["a", "i", "w"], ProverLimits::defaults(), four_at_once);
}

#[test]
fn goals_decided_from_the_last_to_the_first_make_the_same_check() {
    let limits = ProverLimits::defaults().with_work_budget(WORK);
    is_the_same(&["u", "v", "x"], limits, from_the_last);
}

#[test]
fn a_check_decides_the_goals_its_caller_leaves_out() {
    let limits = ProverLimits::defaults().with_work_budget(WORK);
    is_the_same(&["j", "k", "n"], limits, every_other);
}

/// Small changes of a line: what stands for what. Some leave a file that does
/// not read.
const CHANGES: &[(&str, &str)] = &[
    ("≥", ">"),
    ("∧", "∨"),
    (" = ", " ≠ "),
    (" + 1", " + 2"),
    ("then ", "then ¬ "),
    ("true", "false"),
    ("\nrule", "\nconst before: int = 7\nrule"),
];

/// Holds each small change of a form whose name starts with one of `names`,
/// beside the form after it, to the same check from what one before the change
/// showed as from nothing, and back.
fn is_the_same_since_a_change(names: &[&str]) {
    let std = std_loaded().deciding_by(four_at_once);
    let forms: Vec<(&str, String)> = (FORMS.split("=== ").skip(1))
        .map(|form| form.split_once('\n').expect("a form has a name"))
        .filter(|(name, _)| names.iter().any(|one| name.starts_with(one)))
        .map(|(name, text)| (name, format!("# fair\n{text}")))
        .collect();
    let mut all = 0;
    for ((name, text), (_, beside)) in forms.iter().zip(forms.iter().cycle().skip(1)) {
        let of = |text: &str| load(&std, &[("one/a.fair", text), ("two/a.fair", beside)]);
        let first = of(text);
        let shown = first.check_shown().expect("the forms read");
        for (was, to) in CHANGES {
            let changed = text.replacen(was, to, 1);
            if changed == *text {
                continue;
            }
            let (fresh, after) = (of(&changed), of(&changed));
            all += after.check_since(&shown);
            assert_eq!(after.ledger(), fresh.ledger(), "{name}: {changed}");
            assert_eq!(after.open(), fresh.open(), "{name}: {changed}");
            let [found, whole] = [&after, &fresh].map(|one| one.check(None, Vec::new()));
            assert_eq!(found.findings(), whole.findings(), "{name}: {changed}");
            // Then back, from a check that took goals from another itself.
            let Some(after) = after.check_shown() else {
                continue;
            };
            let back = of(text);
            all += back.check_since(&after);
            assert_eq!(back.ledger(), first.ledger(), "{name}: back");
        }
    }
    assert!(all > 0, "no check took a goal from an earlier one");
}

#[test]
fn a_check_from_what_one_before_a_change_showed_is_the_same() {
    is_the_same_since_a_change(&["a", "w"]);
}

#[test]
fn a_check_takes_nothing_from_one_over_another_import() {
    let std = std_loaded();
    let over = |most: &str| {
        let shared = format!("# fair\npub const most: int = {most}\n");
        let shared = load(&std, &[("limits/limits.fair", &shared)]);
        let shared = (shared.keyed_whole(None).expect("it reads")).expect("fmt mints its keys");
        let people = fair_base::fixed!(fair_base::Name, "people");
        let std = std.with_imports([(&people, shared.files())]);
        let std = std.expect("the import reads");
        let text = "# fair\nuse extra.people.limits { most }\n\
                    rule r_few must then ∀ n ∈ int · n > most ⇒ n > 2\n";
        load(&std, &[("a.fair", text)])
    };
    let shown = over("2").check_shown().expect("it reads");
    assert!(over("2").check_since(&shown) > 0);
    let other = over("1");
    assert_eq!(other.check_since(&shown), 0);
    assert_ne!(other.ledger(), over("2").ledger());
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
    let std = std_loaded().deciding_by(four_at_once);
    let below = (
        "two/below/below.fair",
        "# fair\nconst low: int = 0\nrule r_low must then low > 0\n",
    );
    let design = || load(&std, &[CALLED.as_slice(), &[below]].concat());
    let keyed = design().keyed_whole(None).expect("fmt reads");
    let files = keyed.unwrap_or_else(design).files().clone();
    let unread = load(&std, &[UNREAD]).files().clone();
    let files: DesignFiles = (files.texts().iter().chain(unread.texts()))
        .map(|(file, text)| (file.clone(), text.clone()))
        .collect();
    let design = Design::load(&std, files.clone());
    let whole = design.check(None, Vec::new());
    let mut some = 0;
    let mut paths: Vec<_> = (design.parts().iter())
        .filter_map(|part| part.as_node()?.label.path().cloned())
        .collect();
    paths.extend(
        ["shared", "one", "two", "two.below", "bad"].map(|name| name.parse().expect("a path")),
    );
    for path in &paths {
        let alone = Design::load(&std, files.clone()).check_on(path, None, Vec::new());
        let scoped = whole.scope(path).expect("it names a part");
        assert_eq!(
            alone.scope(path).expect("it names a part"),
            scoped,
            "{path}"
        );
        some += scoped.findings.len();
    }
    assert!(some > 3, "the places have findings: {:?}", whole.findings());
    let nowhere = "two.gone".parse().expect("a path");
    let nothing = design.check_on(&nowhere, None, Vec::new());
    assert_eq!(nothing.findings(), []);
    assert!(nothing.scope(&nowhere).is_err());
}
