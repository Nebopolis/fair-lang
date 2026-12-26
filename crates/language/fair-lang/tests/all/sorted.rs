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
    let at = scratch.path().join("design/project.fair");
    Disk::make_dir(at.parent().expect("a file's folder")).expect("mkdir design");
    at.write_whole(&Whole(text.to_owned()))
        .expect("write a design file");
    let tree = WorkingTree::at(scratch.path().to_path_buf());
    let files = DesignFiles::read_from(&tree, &fair_base::fixed!(RepoDir, "design"))
        .expect("read scratch design");
    let kinds = fixture::kinds().expect("fixture kinds");
    let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
    let std = Std::load(&declarations).expect("std loads");
    Design::load(&std, files)
        .keyed_whole(None)
        .expect("formats")
        .expect("keys minted")
}

/// The statement `id` of `sorted`.
fn sorted<'s>(sorted: &'s [Sorted], id: &str) -> &'s Sorted {
    (sorted.iter())
        .find(|statement| statement.statement.id == id)
        .unwrap_or_else(|| panic!("a statement `{id}`: {sorted:#?}"))
}

/// Each name of `paths` with its standing.
fn names(paths: &[(&str, Standing)]) -> Vec<Named> {
    let mut names: Vec<Named> = (paths.iter())
        .map(|&(path, standing)| Named {
            path: path.to_owned(),
            standing,
        })
        .collect();
    names.sort_by(|a, b| (a.standing, &a.path).cmp(&(b.standing, &b.path)));
    names
}

#[test]
fn a_rule_over_an_op_the_code_carries_is_about_the_surface_and_names_the_op() {
    let scratch = Scratch::new().expect("scratch");
    let set = design(&scratch, SORTED).sorted_statements(&BTreeSet::new());
    let rule = sorted(&set, "rule:r_surface");
    assert_eq!(rule.class, Class::Surface, "{rule:#?}");
    assert_eq!(
        rule.names,
        names(&[("Box", Standing::Carried), ("size", Standing::Carried)]),
        "{rule:#?}"
    );
}

#[test]
fn a_rule_over_a_helper_that_reads_the_code_is_about_a_private_item_and_names_the_helper() {
    let scratch = Scratch::new().expect("scratch");
    let set = design(&scratch, SORTED).sorted_statements(&BTreeSet::new());
    let rule = sorted(&set, "rule:r_private");
    assert_eq!(rule.class, Class::Private, "{rule:#?}");
    assert_eq!(
        rule.names,
        names(&[("grown_twice", Standing::Helper)]),
        "{rule:#?}"
    );
}

#[test]
fn a_rule_over_the_designs_values_alone_is_of_the_design() {
    let scratch = Scratch::new().expect("scratch");
    let set = design(&scratch, SORTED).sorted_statements(&BTreeSet::new());
    let rule = sorted(&set, "rule:r_design");
    assert_eq!(rule.class, Class::Design, "{rule:#?}");
    assert_eq!(
        rule.names,
        names(&[("clamp", Standing::Helper), ("LIMIT", Standing::Value)]),
        "{rule:#?}"
    );
}

#[test]
fn a_rule_over_a_carried_op_and_a_helper_says_both() {
    let scratch = Scratch::new().expect("scratch");
    let set = design(&scratch, SORTED).sorted_statements(&BTreeSet::new());
    let rule = sorted(&set, "rule:r_mixed");
    assert_eq!(rule.class, Class::Private, "{rule:#?}");
    assert_eq!(
        rule.names,
        names(&[
            ("grow", Standing::Carried),
            ("grown_twice", Standing::Helper)
        ]),
        "{rule:#?}"
    );
}
