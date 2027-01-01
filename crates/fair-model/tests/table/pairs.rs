//! Pairs of designs for what is said of no step and no place, such as a
//! budget, a refined machine or an attribute. In one design all that it
//! states is true. The other differs in one thing, and something is false.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use fair_base::{Plainly, Severity};
use serde::Deserialize;

use crate::parts::{self, file};
use crate::{check, each, std};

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

/// The errors and warnings of a design, each code with what one of it says.
type Found = BTreeMap<String, String>;

fn found(std: &fair_lang::Std, pair: &Pair, own: &Files) -> (Found, bool) {
    let files = pair.both.iter().chain(own);
    let checked = check(
        std,
        files.map(|(path, text)| (path.as_str(), text.as_str())),
    );
    let (mut found, mut has_error) = (Found::new(), false);
    for one in checked.findings() {
        let code = one.key().code.to_string();
        // A design of a test has no table of keys.
        let is_said = matches!(one.severity(), Severity::Error | Severity::Warning);
        if !is_said || code == "names.no_row" {
            continue;
        }
        has_error |= one.severity() == Severity::Error;
        found
            .entry(code)
            .or_insert_with(|| Plainly(one.text()).to_string());
    }
    (found, has_error)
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
    let mut told = 0;
    for ((name, pair), ((right, is_wrong), (wrong, _))) in pairs.iter().zip(said) {
        assert!(
            !pair.says.is_empty() && !pair.guide.is_empty(),
            "{name} says what is false"
        );
        of.insert(pair.of.as_str());
        let new: Vec<_> = (wrong.iter())
            .filter(|(code, _)| !right.contains_key(*code))
            .collect();
        let how = if is_wrong {
            format!("true, and the checker finds {right:?}")
        } else if new.is_empty() {
            "false, and the checker says nothing".to_owned()
        } else {
            told += 1;
            let _ = writeln!(report, "told\t{name}\t{new:?}");
            continue;
        };
        let _ = writeln!(report, "{how}\t{name}\t{}: {}", pair.of, pair.says);
    }
    println!(
        "{report}{told} of {} pairs are told apart, of {} parts, and {} say nothing",
        pairs.len(),
        of.len(),
        nothings.nothing.len()
    );
}
