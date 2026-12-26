//! What `Design::blinded` keeps of a design and what it takes away: the copy
//! checks as the design does, and holds none of its words.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![expect(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{DesignFile, DesignPath, TextFile};
use fair_edit::TextOfDesign as _;
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Std, fixture};

/// Each form that names a thing by something other than a name alone.
const TEXT: &str = "\
# fair
# Orders wait here.
unit stone
enum Phase = waiting | shipped { crate: text, weight: int }
record Order { phase: Phase, weight: int = 1 }
record Parcel { weight: int, count: int }
const heaviest: stone = 5stone
const greeting: text = \"hello заказ\\n\"
fn weight_shown(weight: int) → text = \"about \" ++ (match weight > 9 | true → \"many\" | false → \"few\")
fn heavier(order: Order) → Order = Order { phase = order.phase, weight = order.weight + 1 }
fn weighed(weight: int) → Order = Order { phase = waiting, weight }
fn crate_of(phase: Phase) → text? = match phase | waiting → none | shipped { @crate } → crate
fn weight_of(either: Order ∪ Parcel) → int = either.weight
rule r_heavier must then ∀ order ∈ Order · heavier(order).weight > order.weight
rule r_weighed must then ∀ weight ∈ int · weight_of(weighed(weight)) = weight
rule r_heaviest must then heaviest > 4stone
var used: int
var seen: int
effect add(more: int) → int writes used
  rule r_added must then used' = used + more ∧ result = used + more
effect told writes seen, used do add(2)
  rule r_told must then seen' = add(2).result
enum state = idle | ready
enum event = load { full: bool } | stop
record bin { state: state }
machine m over bin.state on event initial idle terminal ready otherwise stay
  idle on load { full = true } → ready
rule r_bound for m must when load { @full } ∧ full ∧ state = idle then state' = ready
";

fn std() -> Std {
    let kinds = fixture::kinds().expect("fixture kinds");
    let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
    Std::load(&declarations).expect("std loads")
}

fn design(text: &str) -> Design {
    let path = "orders/orders.fair".parse::<DesignPath>().expect("a path");
    let text = DesignText::read_bytes(text.as_bytes()).expect("design text");
    Design::load(
        &std(),
        [(DesignFile::fair(path), text)].into_iter().collect(),
    )
}

/// The copy as a design, with its one file's text and its key.
fn blinded(design: &Design) -> (Design, String, Vec<(String, String)>) {
    let blinded = design.blinded().expect("a copy");
    let files: Vec<(DesignFile, DesignText)> = (blinded.copy.files().iter())
        .filter_map(|(file, text)| match file {
            TextFile::Fair(path) => Some((DesignFile::fair(path.clone()), text.clone()?)),
            TextFile::Ids => None,
        })
        .collect();
    let [(file, text)] = files.as_slice() else {
        panic!("one file: {files:?}");
    };
    assert!(!file.to_string().contains("orders"), "{file}");
    let text = text.text().to_owned();
    let key = blinded.key.iter();
    let key = key.map(|one| (one.name.to_string(), one.word.to_string()));
    (
        Design::load(&std(), files.into_iter().collect()),
        text,
        key.collect(),
    )
}

/// How often the check of a design finds each kind of thing, but for new
/// nodes and comments.
fn found(design: &Design) -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    for one in design.check(None, Vec::new()).findings() {
        let code = one.key().code.to_string();
        if !["names.no_row", "shapes.prose_comment"].contains(&code.as_str()) {
            *found.entry(code).or_insert(0) += 1;
        }
    }
    found
}

#[test]
fn a_copy_checks_as_its_design_does() {
    let original = design(TEXT);
    let findings = found(&original);
    assert!(
        !findings.keys().any(|code| code.starts_with("names.")
            || code.starts_with("types.")
            || code.starts_with("parse.")),
        "{findings:?}"
    );
    let (copy, text, _) = blinded(&original);
    assert_eq!(found(&copy), findings, "{text}");
}

#[test]
fn a_design_with_errors_gives_a_copy_with_the_same() {
    let wrong = "# fair\nfn cost(phase: int) → int = phase + shipping\nfn shipping(a: text) → int = cost(a)\n";
    let original = design(wrong);
    let findings = found(&original);
    assert!(!findings.is_empty());
    let (copy, text, _) = blinded(&original);
    assert_eq!(found(&copy), findings, "{text}");
    assert!(!text.contains("shipping"), "{text}");
}

#[test]
fn a_copy_holds_no_word_of_its_design() {
    let (_, text, _) = blinded(&design(TEXT));
    for word in [
        "Orders",
        "stone",
        "заказ",
        "Parcel",
        "either",
        "used",
        "told",
        "load",
        "full",
        "wait",
        "Phase",
        "shipped",
        "crate",
        "Order",
        "phase",
        "weight",
        "greeting",
        "hello",
        "shown",
        "kilos",
        "heavier",
        "weighed",
        "r_",
    ] {
        assert!(!text.contains(word), "{word} in:\n{text}");
    }
}

#[test]
fn the_key_gives_each_word_back_once() {
    let (_, text, key) = blinded(&design(TEXT));
    let names: BTreeSet<&String> = key.iter().map(|(name, _)| name).collect();
    assert_eq!(names.len(), key.len(), "{key:?}");
    let of = |word: &str| {
        let found = key.iter().find(|(_, of)| of == word);
        &found.unwrap_or_else(|| panic!("no {word} in {key:?}")).0
    };
    assert!(text.contains(&format!("fn {}(", of("heavier"))), "{text}");
    assert!(text.contains(&format!("record {} ", of("Order"))), "{text}");
    assert!(text.contains(&format!("= 5{}\n", of("stone"))), "{text}");
    assert!(!text.contains(of("orders")), "no line names the folder");
}

#[test]
fn texts_that_were_equal_or_apart_stay_so() {
    let (_, text, _) = blinded(&design(
        "# fair\nconst a: text = \"one\\ttwo\"\nconst b: text = \"one\"\nconst c: text = \"ONE\"\n",
    ));
    assert!(text.contains("\"fgt\\tcnf\""), "{text}");
    assert!(
        text.contains("\"fgt\"") && text.contains("\"FGT\""),
        "{text}"
    );
}

#[test]
fn a_design_that_does_not_read_is_refused_by_its_own_file() {
    let why = design("# fair\nfn (\n").blinded().expect_err("refused");
    assert!(why.to_string().contains("orders/orders.fair"), "{why}");
}
