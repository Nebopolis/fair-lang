//! Each statement sorted by what the code must carry of what it names, with no compile, beside
//! the oracle's fates of the same statements.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![expect(clippy::expect_used, reason = "integration tests fail loudly")]

use std::collections::BTreeSet;

use fair_base::RepoDir;
use fair_form::Whole;
use fair_lang::{Class, Declarations, Design, DesignFiles, Named, Sorted, Standing, Std, fixture};
use fair_os::{Disk, Scratch, WholeFile as _, WorkingTree};

/// `size` and `grow`, which the code carries; `grown_twice`, a helper that calls `grow`; and
/// `clamp`, a helper over the design's own `LIMIT`; with a rule over each.
const SORTED: &str = "# fair 1.0

pub record Box { n: int }
pub fn size(b: Box) → int = b.n
pub fn grow(n: int) → int = n + 1
fn grown_twice(n: int) → int = grow(grow(n))
const LIMIT: int = 5
fn clamp(n: int) → int = match n > LIMIT | true → LIMIT | false → n

rule r_surface must then ∀ b ∈ Box · size(b) ≥ b.n
rule r_private must then ∀ n ∈ int · grown_twice(n) > n
rule r_design must then ∀ n ∈ int · clamp(n) ≤ LIMIT
rule r_mixed must then ∀ n ∈ int · grown_twice(n) = grow(n) + 1
";

/// The design of the one file `text`, with its keys minted.
fn design(scratch: &Scratch, text: &str) -> Design {
    todo!()
}

/// The statement `id` of `sorted`.
fn sorted<'s>(sorted: &'s [Sorted], id: &str) -> &'s Sorted {
    todo!()
}

/// Each name of `paths` with its standing.
fn names(paths: &[(&str, Standing)]) -> Vec<Named> {
    todo!()
}

#[test]
fn a_rule_over_an_op_the_code_carries_is_about_the_surface_and_names_the_op() {
    todo!()
}

#[test]
fn a_rule_over_a_helper_that_reads_the_code_is_about_a_private_item_and_names_the_helper() {
    todo!()
}

#[test]
fn a_rule_over_the_designs_values_alone_is_of_the_design() {
    todo!()
}

#[test]
fn a_rule_over_a_carried_op_and_a_helper_says_both() {
    todo!()
}
