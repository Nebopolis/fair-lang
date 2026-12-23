//! LANGUAGE.md cites, under each section, the cases that show its rules:
//! every case is cited, and every citation names a case.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use std::collections::BTreeSet;
use std::path::Path;

use fair_form::Whole;
use fair_os::Disk;

#[test]
fn every_case_is_cited_by_the_language_and_every_citation_is_a_case() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let Some(Whole(spec)) = Disk::read::<Whole>(&crate_dir.join("LANGUAGE.md"))
        .unwrap()
        .present()
        .unwrap()
    else {
        panic!("LANGUAGE.md reads");
    };
    let cited: BTreeSet<String> = spec
        .lines()
        .filter_map(|line| line.strip_prefix("Cases: "))
        .flat_map(|line| line.split('`').skip(1).step_by(2))
        .map(str::to_owned)
        .collect();
    let cases: BTreeSet<String> = Disk::list(&crate_dir.join("tests/cases-next"))
        .unwrap()
        .unwrap()
        .iter()
        .map(|entry| entry.name().display().to_string())
        .map(|name| {
            name.rsplit_once("__")
                .map_or(name.clone(), |(family, _)| family.to_owned())
        })
        .collect();
    let uncited: Vec<&String> = cases.difference(&cited).collect();
    let unknown: Vec<&String> = cited.difference(&cases).collect();
    assert!(uncited.is_empty(), "cases no section cites: {uncited:#?}");
    assert!(unknown.is_empty(), "citations of no case: {unknown:#?}");
}
