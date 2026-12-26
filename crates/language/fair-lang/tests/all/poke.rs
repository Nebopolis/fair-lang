//! What `Design::poke` says of each small change of a design: a change that a
//! rule rests on is noticed, and one that nothing rests on is not.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![expect(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeMap;

use fair_base::{DesignFile, DesignPath};
use fair_edit::DesignTexts as _;
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Met, Pokes, Std, fixture};

const TEXT: &str = "\
# fair
const most: int = 20
fn fits(n: int) → bool = n ≥ 0 ∧ n ≤ most
rule r_fits_is_not_below must then ∀ n ∈ int · fits(n) ⇒ n ≥ 0
fn left(n: int) → int = most - n
fn is_two(n: int?) → bool = match n | none → false | @at → at = 2
rule r_is_two must then ∀ n ∈ int? · is_two(n) ⇔ n = 2
enum st = idle | busy
enum ev = go | stop
record item { state: st }
var it: item
machine m over it.state on ev initial idle otherwise refuse
  idle on go when it.state = idle → busy
  busy on stop → idle
";

fn unkeyed(text: &str) -> Design {
    over(text, None)
}

/// The design of `text` over the ids table of `since`.
fn over(text: &str, since: Option<&Design>) -> Design {
    let kinds = fixture::kinds().expect("fixture kinds");
    let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
    let std = Std::load(&declarations).expect("std loads");
    let path = "rows/rows.fair".parse::<DesignPath>().expect("design path");
    let text = DesignText::read_bytes(text.as_bytes()).expect("design text");
    let ids = since.and_then(|design| design.files().ids());
    let files = (ids.map(|ids| (DesignFile::IDS, ids.clone())).into_iter())
        .chain([(DesignFile::fair(path), text)]);
    let read = Design::load(&std, files.collect());
    assert_eq!(read.unread(), [] as [DesignPath; 0], "the file reads");
    read
}

fn design(text: &str) -> Design {
    let read = unkeyed(text);
    let keyed = read.keyed_whole(None).expect("keyed");
    keyed.unwrap_or(read)
}

fn poke(design: &Design, scope: Option<&str>) -> Pokes {
    let region = scope.map(|words| design.region(words).expect("a region"));
    let poking = design
        .poking(region.as_ref())
        .expect("std holds what the checks read");
    let poked = (0..poking.count()).filter_map(|nth| poking.poke(nth).expect("a verdict"));
    poking.reported(poked.collect())
}

/// What each change meets, by its line, what it changes and what to.
fn met(pokes: &Pokes) -> BTreeMap<(u32, &str, &str), Met> {
    (pokes.poked.iter())
        .map(|one| {
            let line = one.line.map_or(0, std::num::NonZeroU32::get);
            ((line, one.was.as_str(), one.becomes.as_str()), one.met)
        })
        .collect()
}

#[test]
fn a_change_goes_unnoticed_where_no_rule_rests_on_what_it_changes() {
    let pokes = poke(&design(TEXT), None);
    let expected = [
        ((2, "20", "21"), Met::Unnoticed),
        ((3, "n ≥ 0", "true"), Met::Breaks),
        ((3, "n ≤ most", "true"), Met::Unnoticed),
        ((3, "≥", ">"), Met::Unnoticed),
        ((3, "0", "1"), Met::Unnoticed),
        ((3, "≤", "<"), Met::Unnoticed),
        ((5, "-", "+"), Met::Unread),
        // Nothing binds `at` where the first case answers.
        ((6, "false", "at = 2"), Met::Refused),
        ((6, "false", "true"), Met::Breaks),
        // Then both cases answer alike, which a check of the text finds.
        ((6, "at = 2", "false"), Met::Refused),
        ((6, "=", "≠"), Met::Breaks),
        ((6, "2", "3"), Met::Breaks),
        // The machine's own goals read its steps.
        ((13, "=", "≠"), Met::Unnoticed),
        ((13, "when it.state = idle", ""), Met::Unnoticed),
    ];
    assert_eq!(met(&pokes), expected.into(), "{pokes}");
    assert_eq!(pokes.unshown, []);
}

#[test]
fn a_design_with_no_ids_table_leaves_the_same_changes_unnoticed() {
    let unnoticed = |design: &Design| -> Vec<String> {
        let pokes = poke(design, None);
        let unnoticed = pokes.poked.iter().filter(|one| one.met.is_unnoticed());
        unnoticed.map(ToString::to_string).collect()
    };
    let with = unnoticed(&design(TEXT));
    assert_eq!(with.len(), 8);
    assert_eq!(with, unnoticed(&unkeyed(TEXT)));
}

#[test]
fn a_scope_leaves_the_lines_outside_it_as_they_are() {
    let design = design(TEXT);
    let lines = |scope| -> Vec<u32> {
        let pokes = poke(&design, Some(scope));
        met(&pokes).into_keys().map(|(line, ..)| line).collect()
    };
    assert_eq!(lines("rows.left"), [5]);
    assert_eq!(lines("rows.r_is_two"), [] as [u32; 0]);
    assert_eq!(lines("rows").len(), poke(&design, None).poked.len());
}

/// What the change from `before` to `after` left unnoticed, by line and what is changed there.
fn left(before: &str, after: &str) -> Vec<String> {
    let before = design(before);
    let read = over(after, Some(&before));
    let after = read.keyed_whole(Some(&before)).expect("keyed");
    let after = after.unwrap_or(read);
    let now = after
        .poking_since(&before)
        .expect("std holds what the checks read");
    let was = before.poking(None).expect("std holds what the checks read");
    (0..now.count())
        .filter_map(|nth| now.poke(nth).expect("a verdict"))
        .filter(|one| one.met.is_unnoticed() && !was.leaves(one).expect("a verdict"))
        .map(|one| one.to_string())
        .collect()
}

#[test]
fn a_change_that_takes_a_rule_away_leaves_what_the_rule_noticed() {
    let gone = TEXT.replace(
        "rule r_is_two must then ∀ n ∈ int? · is_two(n) ⇔ n = 2\n",
        "",
    );
    let line = "`fn is_two(n: int?) → bool = match n | none → false | @at → at = 2`";
    let expected = [
        format!("6: with `true` for `false` in {line}"),
        format!("6: with `≠` for `=` in {line}"),
        format!("6: with `3` for `2` in {line}"),
    ];
    assert_eq!(left(TEXT, &gone), expected);
}

#[test]
fn a_change_is_told_only_what_it_left_unnoticed_itself() {
    assert_eq!(left(TEXT, TEXT), [] as [String; 0]);
    let moved = TEXT.replace("most: int = 20", "most: int = 30");
    let line = "`const most: int = 30`";
    let expected = [format!("2: with `31` for `30` in {line}")];
    assert_eq!(
        left(TEXT, &moved),
        expected,
        "what stood unnoticed is not told again"
    );
}

#[test]
fn a_change_is_not_refused_for_a_fault_that_stood_after_it() {
    let text = format!("{TEXT}fn odd(n: int) → bool = n ≥ 0 ∧ n ≤ nowhere\n");
    let pokes = poke(&design(&text), Some("rows.odd"));
    assert_eq!(met(&pokes)[&(15, "n ≥ 0", "true")], Met::Unread, "{pokes}");
}

#[test]
fn a_rule_the_check_does_not_show_is_named_and_holds_no_change() {
    let text = TEXT.replace("⇔ n = 2", "⇔ n = 3");
    let pokes = poke(&design(&text), Some("rows.is_two"));
    let unshown: Vec<String> = pokes.unshown.iter().map(ToString::to_string).collect();
    assert_eq!(unshown, ["rows.r_is_two"]);
    let said = pokes.to_string();
    assert!(
        said.contains("no change is held to rows.r_is_two, which the check does not show"),
        "{said}"
    );
    assert_eq!(met(&pokes)[&(6, "2", "3")], Met::Unnoticed, "{said}");
}
