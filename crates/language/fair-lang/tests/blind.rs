//! What `Design::blinded` keeps of a design and what it takes away: the copy
//! checks as the design does, and holds none of its words.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![expect(clippy::expect_used, reason = "test helpers fail loudly")]

use fair_base::{DesignFile, DesignPath, TextFile};
use fair_edit::TextOfDesign as _;
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Std, fixture};

const TEXT: &str = "\
# fair
# Orders wait here.
enum Phase = waiting | shipped { crate: text }
record Order { phase: Phase, weight: int = 1 }
const greeting: text = \"hello {{least}}\\n\"
const least: int = 3
fn weight_shown(weight: int) → text = \"about \" ++ (match weight > 9 | true → \"many\" | false → \"few\") ++ \" kilos\"
fn heavier(order: Order) → Order = Order { phase = order.phase, weight = order.weight + 1 }
fn weighed(weight: int) → Order = Order { phase = waiting, weight }
fn crate_of(phase: Phase) → text? = match phase | waiting → none | shipped { @crate } → crate
rule r_heavier must then ∀ order ∈ Order · heavier(order).weight > order.weight
rule r_weighed must then ∀ weight ∈ int · weighed(weight).weight = weight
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
    let key = key.map(|(name, of)| (name.to_string(), of.to_string()));
    (
        Design::load(&std(), files.into_iter().collect()),
        text,
        key.collect(),
    )
}

/// What each small change of a design meets, in order.
fn verdicts(design: &Design) -> Vec<String> {
    let asking = design.poking(None).expect("std holds what the checks read");
    let mut met: Vec<String> = (0..asking.count())
        .filter_map(|nth| asking.poke(nth).expect("a verdict"))
        .map(|one| format!("{:?}", one.met))
        .collect();
    met.sort_unstable();
    met
}

#[test]
fn a_copy_checks_as_its_design_does() {
    let original = design(TEXT);
    assert_eq!(original.unread(), [] as [DesignPath; 0], "the file reads");
    let (copy, text, _) = blinded(&original);
    assert_eq!(copy.unread(), [] as [DesignPath; 0], "{text}");
    assert_eq!(verdicts(&copy), verdicts(&original), "{text}");
}

#[test]
fn a_copy_holds_no_word_of_its_design() {
    let (_, text, _) = blinded(&design(TEXT));
    for word in [
        "Orders", "wait", "Phase", "shipped", "crate", "Order", "phase", "weight", "greeting",
        "hello", "shown", "kilos", "heavier", "weighed", "r_",
    ] {
        assert!(!text.contains(word), "{word} in:\n{text}");
    }
}

#[test]
fn the_key_gives_each_name_back_once() {
    let (_, text, key) = blinded(&design(TEXT));
    let of = |path: &str| {
        let mut names = key.iter().filter(|(_, of)| of == path);
        let name = names.next().map(|(name, _)| name.as_str());
        assert!(names.next().is_none(), "{path} twice");
        name.unwrap_or_else(|| panic!("no {path} in {key:?}"))
    };
    let heavier = of("orders.heavier");
    let order = of("orders.Order");
    assert!(text.contains(&format!("fn {heavier}(")), "{text}");
    assert!(text.contains(&format!("record {order} ")), "{text}");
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
