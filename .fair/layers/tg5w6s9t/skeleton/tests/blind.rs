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
    todo!()
}

fn design(text: &str) -> Design {
    todo!()
}

/// The copy as a design, with its one file's text and its key.
fn blinded(design: &Design) -> (Design, String, Vec<(String, String)>) {
    todo!()
}

/// How often the check of a design finds each kind of thing, but for new
/// nodes and comments.
fn found(design: &Design) -> BTreeMap<String, usize> {
    todo!()
}

#[test]
fn a_copy_checks_as_its_design_does() {
    todo!()
}

#[test]
fn a_design_with_errors_gives_a_copy_with_the_same() {
    todo!()
}

#[test]
fn a_copy_holds_no_word_of_its_design() {
    todo!()
}

#[test]
fn the_key_gives_each_word_back_once() {
    todo!()
}

#[test]
fn texts_that_were_equal_or_apart_stay_so() {
    todo!()
}

#[test]
fn a_design_that_does_not_read_is_refused_by_its_own_file() {
    todo!()
}
