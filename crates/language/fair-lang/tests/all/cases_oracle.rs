//! The case oracle: each case's findings differ from the old core's, in
//! `expected-old.txt`, by severity, code and line only as
//! `cases-oracle.tsv` explains, and each row of the table explains a
//! difference.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use fair_base::{DesignFile, Spelt};
use fair_form::Whole;
use fair_lang::{Declarations, Design, DesignFiles, DesignText, Std, fixture};
use fair_os::Disk;

/// The text of the test's own file at `path`, the table or a case's old output.
fn text(path: &Path) -> String {
    match Disk::read::<Whole>(path)
        .expect("the test's file reads")
        .present()
        .expect("the test's file is text")
    {
        Some(Whole(text)) => text,
        None => panic!("{} is text", path.display()),
    }
}

/// A finding as the oracle compares it: `severity[code]` and `file:line`.
type OracleSet = BTreeSet<(String, String)>;

/// A kind of difference: the case, the side (`-` the old core's alone,
/// `+` the new core's alone) and `severity[code]`.
type Difference = (String, String, String);

/// Reads every design file under `root` into `files`, by its path from `root`.
fn read(root: &Path, files: &mut DesignFiles) {
    for at in Disk::files_under(root, |_| false).expect("a design folder reads") {
        let at = at.as_path();
        let from_root = at.strip_prefix(root).unwrap_or(at);
        // The ties table and the settings are no part of the design's text.
        if let Ok(file) = Spelt::<DesignFile>::of_os(from_root.as_os_str())
            && let Some(file) = file.as_text()
        {
            match Disk::read::<DesignText>(at)
                .expect("a design file reads")
                .present()
                .expect("a design file is text")
            {
                Some(text) => files.put(file, text),
                None => panic!("{} is text", at.display()),
            }
        }
    }
}

/// What the new core finds of the design in `dir`.
fn found(std: &Std, dir: &Path) -> OracleSet {
    let mut files = DesignFiles::default();
    read(dir, &mut files);
    let checked = Design::load(std, files).check(Vec::new());
    (checked.findings().iter())
        .map(|found| {
            let code = found.key().code;
            let place = found.design_file().map_or_else(
                || found.at().to_string(),
                |file| {
                    let line = found.line().map_or(0, std::num::NonZeroU32::get);
                    format!("{file}:{line}")
                },
            );
            (format!("{}[{code}]", found.severity()), place)
        })
        .collect()
}

/// What the old core found, as its expected output states it, with what it
/// did not decide as the failure it is.
fn expected(text: &str) -> OracleSet {
    let lines = text.lines().filter(|line| {
        ["error[", "warning[", "note["]
            .iter()
            .any(|severity| line.starts_with(severity))
    });
    let fields = lines.filter_map(|line| {
        let mut words = line.split_whitespace();
        let code = match words.next()?.split_once('[') {
            Some((_, code)) if code.ends_with("undecided]") => format!("error[{code}"),
            Some((severity, code)) => format!("{severity}[{code}"),
            None => return None,
        };
        let place = words.next()?;
        Some((code, place.strip_suffix(':').unwrap_or(place).to_owned()))
    });
    fields.collect()
}

#[test]
fn each_case_differs_from_the_old_core_only_as_the_table_explains() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let table = text(&tests.join("cases-oracle.tsv"));
    let mut kinds = BTreeSet::new();
    let mut rows: BTreeMap<Difference, (usize, &str)> = BTreeMap::new();
    for line in table
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        match line.split('\t').collect::<Vec<_>>()[..] {
            ["kind", name, _] => {
                kinds.insert(name);
            }
            [case, side, code, count, kind] => {
                let count = count.parse().expect("a row's count is a number");
                let key = (case.to_owned(), side.to_owned(), code.to_owned());
                rows.insert(key, (count, kind));
            }
            _ => panic!("malformed row: {line}"),
        }
    }
    let kindless: Vec<_> = (rows.iter())
        .filter(|(_, (_, kind))| !kinds.contains(kind))
        .collect();
    assert!(kindless.is_empty(), "rows of no kind: {kindless:#?}");

    // Std over the language's test kinds, as the cases are written.
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let mut differences: BTreeMap<Difference, usize> = BTreeMap::new();
    let mut cases: Vec<_> = Disk::list(&tests.join("cases-next"))
        .expect("the cases read")
        .expect("the cases are there")
        .iter()
        .map(|entry| entry.path().to_path_buf())
        .collect();
    cases.sort();
    for case in cases {
        let name = case.file_name().map(|n| n.display().to_string());
        let name = name.expect("a case has a name");
        let old = text(&case.join("expected-old.txt"));
        let (old, new) = (expected(&old), found(&std, &case.join("design")));
        for (side, only) in [("-", old.difference(&new)), ("+", new.difference(&old))] {
            for (code, _) in only {
                let key = (name.clone(), side.to_owned(), code.clone());
                *differences.entry(key).or_default() += 1;
            }
        }
    }
    let unexplained: Vec<String> = (differences.iter())
        .filter(|(key, count)| rows.get(*key).map(|(want, _)| want) != Some(*count))
        .map(|((case, side, code), count)| format!("{case}\t{side}\t{code}\t{count}"))
        .collect();
    let stale: Vec<String> = (rows.keys())
        .filter(|key| !differences.contains_key(*key))
        .map(|(case, side, code)| format!("{case}\t{side}\t{code}"))
        .collect();
    assert!(
        unexplained.is_empty() && stale.is_empty(),
        "differences the table does not explain: {unexplained:#?}\nrows that explain none: {stale:#?}"
    );
}
