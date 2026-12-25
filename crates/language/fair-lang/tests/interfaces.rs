//! What the check says of an export whose signature changed against the
//! design at the base.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![expect(clippy::expect_used, reason = "test helpers fail loudly")]

use fair_base::{DesignFile, DesignPath, TextFile};
use fair_edit::DesignTexts as _;
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Std, fixture};

const TYPES: &str = "use std.clock
pub interface Named
  op label(text) → text
pub record base { n: int }
pub record job { ...base, title: text }
  provides Named
    op label = this.title
pub record other { n: int }
pub enum color = red | green | blue
  subset warm = red
pub type small = int where 0 ≤ self
";

fn std_loaded() -> Std {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    Std::load(&declarations).expect("std loads")
}

fn design(std: &Std, line: &str, since: Option<&Design>) -> Design {
    let path = "a/x.fair".parse::<DesignPath>().expect("a design path");
    let text = format!("# fair\n{TYPES}{line}\n");
    let text = DesignText::read_bytes(text.as_bytes()).expect("design text");
    let ids = since.and_then(|since| since.files().texts().get(&TextFile::Ids).cloned());
    let files = std::iter::once((DesignFile::fair(path), text))
        .chain(ids.map(|ids| (DesignFile::IDS, ids)));
    let read = Design::load(std, files.collect());
    let whole = read.keyed_whole(since).expect("the design keys");
    whole.unwrap_or(read)
}

/// The codes of the interface findings of the change of an export's line from `was` to `now`.
fn changed(std: &Std, was: &str, now: &str) -> Vec<String> {
    let base = design(std, was, None);
    let after = design(std, now, Some(&base));
    let clean = |design: &Design| {
        let checked = design.check(None, Vec::new());
        let codes = checked.findings().iter().map(ToString::to_string);
        codes
            .filter(|said| said.starts_with("error[types") || said.starts_with("error[names"))
            .collect::<Vec<_>>()
    };
    assert_eq!(clean(&base), Vec::<String>::new(), "{was}");
    assert_eq!(clean(&after), Vec::<String>::new(), "{now}");
    let checked = after.check(Some(&base), Vec::new());
    (checked.findings().iter())
        .map(|one| one.key().code.to_string())
        .filter(|code| code.starts_with("interfaces."))
        .collect()
}

/// Each type `had` and the type `asked`, where every value of `had` is one of `asked`.
const WIDER: &[(&str, &str)] = &[
    ("int", "int"),
    ("duration", "duration"),
    ("clock.limit", "clock.limit"),
    ("other", "other"),
    ("int", "ratio"),
    ("int", "int?"),
    ("int?", "int? ∪ text"),
    ("int", "int ∪ text"),
    ("int ∪ text", "int ∪ text ∪ bool"),
    ("list[int]", "list[ratio]"),
    ("list[int]", "list[int?]"),
    ("map[text, int]", "map[text, int?]"),
    ("(int, text)", "(int?, text)"),
    ("color.warm", "color"),
    ("list[color.warm]", "list[color]"),
    ("job", "base"),
    ("job", "Named"),
    ("small", "int"),
    ("small", "small?"),
    ("small", "small ∪ text"),
    ("small ∪ text", "small ∪ text"),
    ("small ∪ text", "small? ∪ text"),
    ("list[small]", "list[small?]"),
];

/// Two types of which neither holds each value of the other.
const APART: &[(&str, &str)] = &[
    ("int", "text"),
    ("int", "bool"),
    ("path", "text"),
    ("int", "list[int]"),
    ("list[int]", "set[int]"),
    ("list[int]", "list[text]"),
    ("map[text, int]", "map[text, bool]"),
    ("(int, text)", "(text, int)"),
    ("job", "other"),
    ("job", "color"),
    ("int?", "text?"),
    ("other", "Named"),
];

fn takes(ty: &str) -> String {
    format!("pub fn f(x: {ty}) → bool ∈ bool")
}

fn gives(ty: &str) -> String {
    format!("pub interface I\n  op f(int) → {ty}")
}

#[test]
fn an_export_that_takes_or_gives_another_type_is_told() {
    let std = std_loaded();
    // Each change of a type, and whether every value of the first is one of the second.
    let wider = WIDER.iter().map(|(had, asked)| (*had, *asked, true));
    let less = (WIDER.iter().filter(|(had, asked)| had != asked))
        .chain(APART)
        .map(|(had, asked)| (*asked, *had, false));
    let apart = APART.iter().map(|(one, other)| (*one, *other, false));
    let mut wrong: Vec<String> = Vec::new();
    for (had, asked, holds) in wider.chain(less).chain(apart) {
        let mut told = |was: &str, now: &str, code: &str| {
            let codes = changed(&std, was, now);
            if codes != (if holds { vec![] } else { vec![code] }) {
                wrong.push(format!("{was}, then {now}: {codes:?}"));
            }
        };
        told(&takes(had), &takes(asked), "interfaces.narrowed");
        told(&gives(asked), &gives(had), "interfaces.widened");
    }
    assert_eq!(wrong, Vec::<String>::new());
}

#[test]
fn a_function_made_generic_still_takes_what_it_took() {
    let std = std_loaded();
    let was = "pub fn f(x: list[int], y: int) → bool ∈ bool";
    let now = "pub fn f[T](x: list[T], y: T) → bool ∈ bool";
    assert_eq!(changed(&std, was, now), Vec::<String>::new());
    assert_eq!(changed(&std, now, was), ["interfaces.narrowed"]);
}

#[test]
fn an_export_over_a_generic_interface_is_told_only_where_it_changed() {
    let std = std_loaded();
    let form = |takes: &str| {
        format!(
            "pub interface Form[T]\n  op read(text) → T\npub fn f[T](x: Form[{takes}]) → bool ∈ bool"
        )
    };
    assert_eq!(changed(&std, &form("T"), &form("T")), Vec::<String>::new());
    let was = changed(&std, &form("int"), &form("text"));
    assert_eq!(was, ["interfaces.narrowed"]);
}

#[test]
fn an_export_that_gains_or_loses_its_result_is_told() {
    let std = std_loaded();
    let (none, some) = (
        "pub interface I\n  op f(int)",
        "pub interface I\n  op f(int) → int",
    );
    assert_eq!(changed(&std, none, some), ["interfaces.widened"]);
    assert_eq!(changed(&std, some, none), ["interfaces.widened"]);
}
