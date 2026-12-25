//! What `Design::walk_from` shows at each step from a design's entrypoints.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![expect(clippy::expect_used, reason = "test helpers fail loudly")]

use fair_base::{DesignFile, DesignPath};
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Std, fixture};

const TEXT: &str = "\
# fair
section selling
pub fn cost(n: int) → int = with_tax(n × price)
fn with_tax(paid: int) → int = paid + tax(paid)
fn tax(paid: int) → int ∈ int where self ≥ 0
const price: int = 3
rule r_cost must then ∀ n ∈ int · n ≥ 0 ⇒ cost(n) ≥ n
pub record Tally { of: int }
  pub op twice(self) → int = doubled(self)
fn doubled(tally: Tally) → int = tally.of + tally.of
enum st = idle | busy
enum ev = go
record item { state: st }
var it: item
machine m over it.state on ev initial idle terminal busy otherwise refuse
  idle on go when price = 3 → busy
";

fn read(text: &str) -> Design {
    let kinds = fixture::kinds().expect("fixture kinds");
    let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
    let std = Std::load(&declarations).expect("std loads");
    let path = "shop/shop.fair".parse::<DesignPath>().expect("a path");
    let text = DesignText::read_bytes(text.as_bytes()).expect("design text");
    let read = Design::load(&std, [(DesignFile::fair(path), text)].into_iter().collect());
    assert_eq!(read.unread(), [] as [DesignPath; 0], "the file reads");
    let keyed = read.keyed_whole(None).expect("keyed");
    keyed.unwrap_or(read)
}

fn walk(scope: Option<&str>) -> String {
    let design = read(TEXT);
    let region = scope.map(|words| design.region(words).expect("a region"));
    design.walk_from(region.as_ref()).to_string()
}

/// The names under each heading of a step, by the second word of each line.
fn under(said: &str, heading: &str) -> Vec<String> {
    let lines = said.lines().skip_while(|line| !line.starts_with(heading));
    let lines = lines.skip(1).take_while(|line| line.starts_with("  "));
    let names = lines.filter_map(|line| line.split_whitespace().nth(1));
    names.map(str::to_owned).collect()
}

#[test]
fn the_layers_start_at_what_no_other_reads() {
    let said = walk(None);
    assert_eq!(
        under(&said, "layer 1"),
        ["shop.cost", "shop.Tally", "shop.m"],
        "of two that read each other, the exported one: {said}"
    );
    assert_eq!(
        under(&said, "layer 2"),
        [
            "shop.with_tax",
            "shop.price",
            "shop.doubled",
            "shop.st",
            "shop.ev",
            "shop.item",
            "shop.it"
        ],
        "{said}"
    );
    assert_eq!(under(&said, "layer 3"), ["shop.tax"], "{said}");
    assert!(!said.contains("layer 4"), "{said}");
    let cost = said.lines().find(|line| line.contains("shop.cost"));
    assert!(cost.expect("its line").ends_with("[1 rule]"), "{said}");
}

#[test]
fn a_node_shows_its_lines_and_what_to_open() {
    let said = walk(Some("shop.cost"));
    assert!(said.contains("\n  pub fn cost(n: int)"), "{said}");
    assert_eq!(under(&said, "held to"), ["shop.r_cost"], "{said}");
    assert_eq!(under(&said, "open next"), ["shop.with_tax", "shop.price"]);
    assert_eq!(under(&said, "and below, trusts"), ["shop.tax"], "{said}");
    assert!(!said.contains("\ntrusts"), "{said}");
}

#[test]
fn a_node_says_what_it_trusts_and_which_machines_read_it() {
    let said = walk(Some("shop.with_tax"));
    assert_eq!(under(&said, "trusts"), ["shop.tax"], "{said}");
    assert!(said.contains("(stated, not computed)"), "{said}");
    let said = walk(Some("shop.Tally"));
    assert!(!said.contains("  pub op twice"), "{said}");
    assert_eq!(under(&said, "open next"), ["shop.Tally.twice"], "{said}");
    let said = walk(Some("shop.price"));
    assert_eq!(under(&said, "machines and effects"), ["shop.m"], "{said}");
}

fn walk_of(text: &str, scope: &str) -> String {
    let design = read(text);
    let region = design.region(scope).expect("a region");
    design.walk_from(Some(&region)).to_string()
}

#[test]
fn a_case_line_and_a_provider_are_read_for_what_they_trust() {
    let text = "\
# fair
fn cost(n: int) → int = pick(n)
fn pick(n: int) → int
  | 0 → 0
  | _ → tax(n)
fn tax(n: int) → int
interface Sized
  op size() → int
record tag { n: int }
  provides Sized
    op size = n
fn size_of(sized: Sized) → int = sized.size()
";
    let said = walk_of(text, "shop.cost");
    assert_eq!(under(&said, "and below, trusts"), ["shop.tax"], "{said}");
    let said = walk_of(text, "shop.size_of");
    assert_eq!(under(&said, "trusts"), ["shop.Sized.size"], "{said}");
}

#[test]
fn a_section_and_a_part_that_holds_only_rules_have_layers_of_their_own() {
    let text = "\
# fair
section costs
fn cost(n: int) → int = n + 1
section laws
rule r_more must then ∀ n ∈ int · cost(n) > n
section rest
const price: int = 3
";
    let said = walk_of(text, "shop.costs");
    assert_eq!(under(&said, "layer 1"), ["shop.cost"], "{said}");
    let said = walk_of(text, "shop.laws");
    assert!(said.starts_with("nothing here but rules"), "{said}");
    let heading = "rules on what stands elsewhere";
    assert_eq!(under(&said, heading), ["shop.r_more"], "{said}");
}

#[test]
fn a_type_is_held_to_the_rules_of_its_ops() {
    let text = "\
# fair
record Tally { all: int }
  op twice(self) → int = self.all + self.all
rule r_op must then ∀ tally ∈ Tally · tally.twice() = tally.all + tally.all
";
    let said = walk_of(text, "shop.Tally");
    assert_eq!(under(&said, "held to"), ["shop.r_op"], "{said}");
}
