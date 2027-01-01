//! Pairs of designs for what is said of no step and no place, such as a
//! budget, a refined machine or an attribute. In one design all that it
//! states is true. The other differs in one thing, and something is false.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use fair_base::{Plainly, Severity};
use serde::Deserialize;

use crate::parts::{self, file};
use crate::{UNCLEAR, each, hold_to, load, std};

/// A design, by the path of each of its files.
type Files = BTreeMap<String, String>;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    /// The part of the grammar, or the attribute, that the two differ in.
    of: String,
    /// What is false in the wrong design.
    says: String,
    /// The guide's section and bullet that says so.
    guide: String,
    /// Where the guide does not say that the wrong design is wrong, what it does say.
    #[serde(default)]
    unclear: Option<String>,
    /// Files of both.
    #[serde(default)]
    both: Files,
    right: Files,
    wrong: Files,
}

/// A part with which a design says nothing that can be false.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {
    of: String,
    /// The guide's words for it.
    why: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothings {
    nothing: Vec<Nothing>,
}

/// The findings of a design, each code with what one of it says.
type Found = BTreeMap<String, String>;

fn found(std: &fair_lang::Std, pair: &Pair, own: &Files) -> (Found, bool) {
    let files = pair.both.iter().chain(own);
    let design = load(
        std,
        files.map(|(path, text)| (path.as_str(), text.as_str())),
    );
    // A deliverable is one only with its key. A design that does not read gets none.
    let keyed = design.keyed_whole(None).ok().flatten();
    let checked = keyed.unwrap_or(design).check(Vec::new());
    let (mut found, mut has_error) = (Found::new(), false);
    for one in checked.findings() {
        let code = one.key().code.to_string();
        if code == "names.no_row" {
            continue;
        }
        has_error |= one.severity() == Severity::Error;
        found
            .entry(code)
            .or_insert_with(|| format!("{:?}: {}", one.severity(), Plainly(one.text())));
    }
    (found, has_error)
}

/// The text of each file of each pair.
pub(crate) fn texts() -> Vec<String> {
    let pairs = parts::each::<Pair>("pairs").into_values();
    let files = pairs.flat_map(|pair| [pair.both, pair.right, pair.wrong]);
    files.flat_map(Files::into_values).collect()
}

#[test]
fn the_checker_tells_the_designs_of_each_pair_apart() {
    let pairs: Vec<(String, Pair)> = parts::each("pairs").into_iter().collect();
    let nothings: Nothings = file(&parts::folder().join("nothing.toml"));
    for one in &nothings.nothing {
        assert!(!one.why.is_empty(), "{} says why", one.of);
    }
    let std = std();
    let said = each(&pairs, |(_, pair)| {
        (
            found(&std, pair, &pair.right),
            found(&std, pair, &pair.wrong),
        )
    });
    let (mut report, mut of) = (String::new(), BTreeSet::new());
    let mut lines = BTreeSet::new();
    for ((name, pair), ((right, is_wrong), (wrong, _))) in pairs.iter().zip(said) {
        assert!(
            !pair.says.is_empty() && !pair.guide.is_empty(),
            "{name} says what is false"
        );
        of.insert(pair.of.as_str());
        let new: Vec<_> = (wrong.iter())
            .filter(|(code, _)| !right.contains_key(*code))
            .collect();
        let (how, said) = if is_wrong {
            let mut errors = right.iter().filter(|(_, text)| text.starts_with("Error"));
            let is_undecided = errors.all(|(code, _)| code.ends_with("undecided"));
            let how = if is_undecided {
                "true-but-undecided"
            } else {
                "true-but-breaks"
            };
            (how, format!("{right:?}"))
        } else if new.is_empty() {
            ("false-but-silent", pair.says.clone())
        } else {
            let _ = writeln!(report, "told\t{name}\t{new:?}");
            continue;
        };
        let how = pair.unclear.as_ref().map_or(how, |_| UNCLEAR);
        let line = format!("{how}\t{name}");
        let _ = writeln!(report, "{line}\t{}\t{said}", pair.of);
        lines.insert(line);
    }
    println!(
        "{report}{} of {} pairs are told apart, of {} parts, and {} say nothing",
        pairs.len() - lines.len(),
        pairs.len(),
        of.len(),
        nothings.nothing.len()
    );
    hold_to("known_pairs.tsv", &lines, |_| true);
}
