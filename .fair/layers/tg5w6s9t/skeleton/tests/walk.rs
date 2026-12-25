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
    todo!()
}

fn walk(scope: Option<&str>) -> String {
    todo!()
}

/// The names under each heading of a step, by the second word of each line.
fn under(said: &str, heading: &str) -> Vec<String> {
    todo!()
}

#[test]
fn the_layers_start_at_what_no_other_reads() {
    todo!()
}

#[test]
fn a_node_shows_its_lines_and_what_to_open() {
    todo!()
}

#[test]
fn a_node_says_what_it_trusts_and_which_machines_read_it() {
    todo!()
}

fn walk_of(text: &str, scope: &str) -> String {
    todo!()
}

#[test]
fn a_case_line_and_a_provider_are_read_for_what_they_trust() {
    todo!()
}

#[test]
fn a_section_and_a_part_that_holds_only_rules_have_layers_of_their_own() {
    todo!()
}

#[test]
fn a_type_is_held_to_the_rules_of_its_ops() {
    todo!()
}
