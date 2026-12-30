//! A check is the same however its goals are decided: one after another, side
//! by side, in any order, some of them by the check itself, or some of them by
//! a check of the design before a change. A check of one node or folder finds
//! there what the whole check does.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::cell::Cell;
use std::num::{NonZeroU64, NonZeroUsize};
use std::sync::{Arc, Mutex};

use fair_base::DesignFile;
use fair_edit::{DesignTexts as _, TextOfDesign as _};
use fair_form::{Format as _, Json};
use fair_lang::{
    Declarations, Design, DesignFiles, DesignText, EachBelow, EditRequest, EvidenceKind,
    KeepsChecks, ProverLimits, RowOutcome, Shown, Std, fixture,
};
use fair_os::side_by_side;

/// Small designs of every form of rule, each under a line of its name.
const FORMS: &str = include_str!("../settles/forms.txt");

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
            [&by_each, &in_turn].map(|one| one.check_with_limits(Vec::new(), limits));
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
    // These leave an error, which is told where it is and leaves the rest as it was.
    ("' = ", "' = nothing_here + "),
    ("then ", "then nothing_here ∧ "),
    (" → int = ", " → int = nothing_here + "),
];

/// Holds the check of `now` to the same from what the one of `was` showed as
/// from nothing. How many goals it took.
fn is_the_same_since(was: &Design, now: &Design, name: &str) -> usize {
    let [after, fresh] = [(); 2].map(|()| Design::load(was.std(), now.files().clone()));
    let taken = after.check_since(&was.check_shown().expect("it reads"));
    assert_eq!(after.ledger(), fresh.ledger(), "{name}");
    assert_eq!(after.open(), fresh.open(), "{name}");
    let [found, whole] = [&after, &fresh].map(|one| one.check(Vec::new()));
    assert_eq!(found.findings(), whole.findings(), "{name}");
    taken
}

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
            all += is_the_same_since(&first, &of(&changed), &format!("{name}: {changed}"));
            // Then back, from a check that took goals from another itself.
            let after = of(&changed);
            all += after.check_since(&shown);
            if after.check_shown().is_some() {
                all += is_the_same_since(&after, &first, &format!("{name}: back"));
            }
        }
    }
    assert!(all > 0, "no check took a goal from an earlier one");
}

#[test]
fn a_check_from_what_one_before_a_change_showed_is_the_same() {
    is_the_same_since_a_change(&["a", "w"]);
}

#[test]
fn a_goal_that_held_beside_an_error_is_asked_again_once_it_is_put_right() {
    let std = std_loaded();
    let of = |sets: &str| {
        let text = format!(
            "# fair\nenum state = idle | done\nenum event = go\nrecord task {{ state: state }}\n\
            record other {{ state: state }}\nvar seen: int\nvar kept: int\n\
            effect note(n: int) writes seen\n  rule r_note must then seen' = {sets}\n\
            effect copied(n: int) writes kept\n  rule r_copied must then kept' = seen + n\n\
            machine m over task.state on event initial idle terminal done otherwise stay\n  \
            idle on go → done do note(1)\n\
            machine w over other.state on event initial idle terminal done otherwise stay\n  \
            idle on go → done do copied(0)\n\
            rule r_seen must then seen ≥ 0\nrule r_kept must then kept ≥ 0\n"
        );
        load(&std, &[("a.fair", &text)])
    };
    let failed = of("nothing_here");
    for (sets, name) in [("n", "it holds"), ("n - 5", "it breaks")] {
        is_the_same_since(&failed, &of(sets), &format!("put right, and {name}"));
        is_the_same_since(&of(sets), &failed, &format!("the error comes after {name}"));
    }
}

#[test]
fn a_contract_the_check_cannot_answer_for_is_not_asked_again_until_it_changes() {
    let std = std_loaded();
    let of = |then: &str| {
        let text = format!(
            "# fair\nfn told(t: text) → text ∈ text\n\
            fn untold(t: text) → text ∈ text where told(self) = {then}\n"
        );
        load(&std, &[("a.fair", &text)])
    };
    let is_open = |design: &Design| {
        let rows = design.ledger().rows().iter();
        let open = rows.filter(|row| matches!(row.outcome(), RowOutcome::Undecided(_)));
        open.map(|row| (row.at.to_string(), row.reason().is_some()))
            .collect::<Vec<_>>()
    };
    let first = of("t");
    let open = is_open(&first);
    assert_eq!(open.len(), 1, "{open:?}");
    let held = (first.ledger().rows().iter())
        .filter(|row| matches!(row.outcome(), RowOutcome::Holds(_)))
        .count();
    // The one left open is taken beside those that hold and are not evaluated.
    let same = of("t");
    let taken = is_the_same_since(&first, &same, "nothing changed");
    let changed = is_the_same_since(&first, &of("t ++ t"), "its contract changed");
    assert!(0 < taken && taken <= held + 1, "{taken} of {held}");
    assert!(changed < taken, "{changed} of {taken}");
    let none = "# fair\nfn told(t: text) → text ∈ text\n";
    let none = load(&std, &[("a.fair", none)]);
    let without = is_the_same_since(
        &none,
        &load(
            &std,
            &[("a.fair", "# fair\nfn told(t: text) → text ∈ text\n")],
        ),
        "no contract",
    );
    assert_eq!(taken, without + 1);
}

#[test]
fn what_calls_make_of_a_number_is_asked_once_beside_the_other_goals_and_kept() {
    let std = std_loaded().deciding_by(four_at_once);
    let of = |less: &str| {
        let text = format!(
            "# fair\nfn down(n: int) → int = n - {less}\n\
             fn go(m: int, n: int) → int = match m ≤ 0 ∨ n ≤ 0 | true → 0 \
             | false → go(down(m), n + 1) + go(m, n - 1)\n  \
             via ends_by {{ count = m }}\n  via ends_by {{ count = n }}\n"
        );
        load(&std, &[("a.fair", &text)])
    };
    let outcomes = |design: &Design| {
        let rows = design.ledger().rows().iter();
        let own = rows.filter(|row| row.at.to_string().starts_with("a.fair"));
        own.map(|row| row.outcome().is_shown()).collect::<Vec<_>>()
    };
    let [first, broken] = ["1", "0"].map(of);
    // Of each number, whether the call makes it less, and whether no greater. The second call
    // hands on `m` as it is.
    assert_eq!(outcomes(&first), [true, true, false, false, true, true]);
    assert_eq!(outcomes(&broken), [false, true, false, false, true, true]);
    let endless = |design: &Design| {
        let checked = design.check(Vec::new());
        let codes = checked.findings().iter().map(|one| one.key().code);
        codes
            .filter(|code| code.to_string() == "types.recursion")
            .count()
    };
    assert_eq!([&first, &broken].map(endless), [0, 1]);
    assert!(is_the_same_since(&first, &of("1"), "nothing changed") >= 4);
    is_the_same_since(&first, &broken, "a call makes a number no less now");
    is_the_same_since(&broken, &first, "it makes it less again");
}

#[test]
fn a_goal_takes_nothing_from_another_that_had_its_name() {
    let std = std_loaded().deciding_by(four_at_once);
    let [holds, breaks] = ["n + 1 > n", "n > 2"]
        .map(|then| format!("# fair\nrule r_RULE must then ∀ n ∈ int · {then}\n"));
    let holds = holds.replace("RULE", "holds");
    let breaks = breaks.replace("RULE", "breaks");
    let [first, second] = [[&holds, &breaks], [&breaks, &holds]]
        .map(|[a, b]| load(&std, &[("one/a.fair", a), ("one/b.fair", b)]));
    is_the_same_since(&first, &second, "two files trade their names");

    let keyed = first.keyed_whole(None).expect("it reads");
    let keyed = keyed.expect("fmt mints its keys");
    let table = keyed.files().ids().expect("a table of keys").text();
    let row = |rule: &str| table.lines().find(|line| line.contains(rule));
    let [one, other] = ["r_holds", "r_breaks"].map(|rule| {
        let row = row(rule).expect("each rule has a key");
        row.split_once('\t').expect("a key comes first").0
    });
    let swapped = (table.replace(one, "KEY").replace(other, one)).replace("KEY", other);
    let texts = keyed.files().texts().iter();
    let mut files: Vec<(DesignFile, DesignText)> = texts
        .map(|(file, text)| (file.clone().into(), text.clone()))
        .collect();
    files.retain(|(file, _)| *file != DesignFile::IDS);
    let swapped = DesignText::read_bytes(swapped.as_bytes()).expect("a table is text");
    files.push((DesignFile::IDS, swapped));
    let swapped = Design::load(&std, files.into_iter().collect());
    is_the_same_since(&keyed, &swapped, "two rules trade their keys");

    // Which of the three calls a goal is about shifts with the types of the
    // parameters, and neither the line they stand on nor their count changes.
    let calls = |first: &str, last: &str| {
        let text = format!(
            "# fair\ntype Few = int where self ≥ 0\nfn one(n: {first}) → int = n\n\
             fn two(n: Few) → int = n\nfn three(n: {last}) → int = n\n\
             const total: int = one(1) + two(0 - 5) + three(0 - 7)\n"
        );
        load(&std, &[("a.fair", &text)])
    };
    let [before, after] = [calls("Few", "int"), calls("int", "Few")];
    is_the_same_since(&before, &after, "the first call asks nothing now");
    is_the_same_since(&after, &before, "the last call asks nothing now");
}

/// Keeps the text of the last check alone, and gives it back with `proved`
/// written as `gives`.
struct LastCheck {
    text: Mutex<Option<String>>,
    gives: &'static str,
}

impl LastCheck {
    fn giving(gives: &'static str) -> Arc<LastCheck> {
        let text = Mutex::default();
        Arc::new(LastCheck { text, gives })
    }
}

impl KeepsChecks for LastCheck {
    fn nearest(&self, _: &Design) -> Option<Shown> {
        let text = self.text.lock().expect("no test fails with it").clone()?;
        let text = text.replace("\"proved\"", self.gives);
        let Json(shown) = Json::read_bytes(text.as_bytes()).expect("it is what was kept");
        Some(shown)
    }

    fn keep(&self, _: &Design, shown: &Shown) {
        let text = Json(shown).pretty().expect("it has a JSON form");
        *self.text.lock().expect("no test fails with it") = Some(text);
    }
}

/// Whoever asks first for what a check finds has it made from the last one
/// kept, over an import too, and the answer is that of a check from nothing.
/// A kept word that no check gives shows which goals were not asked.
#[test]
fn a_check_over_a_std_that_keeps_checks_starts_from_the_last() {
    let shared = "# fair\npub const most: int = 9\n";
    let shared = load(&std_loaded(), &[("limits/limits.fair", shared)]);
    let shared = (shared.keyed_whole(None).expect("it reads")).expect("fmt mints its keys");
    let people = fair_base::fixed!(fair_base::Name, "people");
    let importing = |std: Std| {
        std.with_imports([(&people, shared.files())])
            .expect("it reads")
    };
    let bare = std_loaded();
    let [keeping, marking] = ["\"proved\"", "\"unwritten\""]
        .map(|gives| importing(bare.clone().keeping_checks(LastCheck::giving(gives))));
    let bare = importing(bare);
    let found = |std: &Std, least: &str| {
        let less = "# fair\nrule r_less must then ∀ a, b ∈ int · a < b ⇒ ¬ (b < a)\n";
        let more = format!(
            "# fair\nuse extra.people.limits {{ most }}\n\
             rule r_more must then ∀ n ∈ int · n > most ⇒ n > {least}\n"
        );
        let design = load(std, &[("one/a.fair", less), ("two/a.fair", &more)]);
        let ledger = design.ledger().clone();
        (ledger, design.check(Vec::new()).findings().to_vec())
    };
    for least in ["2", "2", "11", "2"] {
        assert_eq!(found(&keeping, least), found(&bare, least), "{least}");
    }

    let taken = |least: &str| {
        let (ledger, _) = found(&marking, least);
        let marked = RowOutcome::Holds(EvidenceKind::Unwritten);
        let rows = ledger.rows().iter();
        rows.filter(|row| row.outcome() == marked).count()
    };
    // Neither rule is asked again, then the one that is another now is.
    assert_eq!(["2", "2", "11"].map(taken), [0, 2, 1]);
}

/// The check of the design an edit would make takes what a kept check showed,
/// and leaves in its place what is kept.
#[test]
fn a_design_made_to_try_an_edit_is_checked_from_a_kept_check_and_not_kept() {
    let last = LastCheck::giving("\"unwritten\"");
    let kept = || last.text.lock().expect("no test fails with it").clone();
    let less = "# fair\nrule r_less must then ∀ a, b ∈ int · a < b ⇒ ¬ (b < a)\n";
    let more = "# fair\nconst most: int = 9\nrule r_more must then ∀ a ∈ int · a > most ⇒ a > 2\n";
    let keyed = load(&std_loaded(), &[("one/a.fair", less), ("two/a.fair", more)]);
    let keyed = (keyed.keyed_whole(None).expect("it reads")).expect("fmt mints its keys");
    let std = std_loaded().keeping_checks(last.clone());
    let design = Design::load(&std, keyed.files().clone());
    let _ = design.ledger();
    let before = kept();
    assert!(before.is_some());

    let edit = design.edit(&EditRequest::Rename {
        node: "two.most".parse().expect("it is a path"),
        to: "least".parse().expect("it is a name"),
    });
    let edit = edit.expect("the rename is made");
    let taken = (edit.after().ledger().rows().iter())
        .filter(|row| row.outcome() == RowOutcome::Holds(EvidenceKind::Unwritten));
    assert!(taken.count() > 0);
    assert_eq!(kept(), before);

    let _ = Design::load(&std, edit.files().clone()).ledger();
    assert_ne!(kept(), before);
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
    let whole = design.check(Vec::new());
    let mut some = 0;
    let mut paths: Vec<_> = (design.parts().iter())
        .filter_map(|part| part.as_node()?.label.path().cloned())
        .collect();
    paths.extend(
        ["shared", "one", "two", "two.below", "bad"].map(|name| name.parse().expect("a path")),
    );
    for path in &paths {
        let alone = Design::load(&std, files.clone()).check_on(path, Vec::new());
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
    let nothing = design.check_on(&nowhere, Vec::new());
    assert_eq!(nothing.findings(), []);
    assert!(nothing.scope(&nowhere).is_err());
}
