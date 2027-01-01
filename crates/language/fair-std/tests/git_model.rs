//! One small repository of blobs, trees and commits in which each fact std.git
//! states holds, so no fact of git rules out another: `git_model.fair` answers
//! each function that has no body in std.git, and each fact is computed there
//! from the text the module ships.

#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

mod computed;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use computed::{truths, words};

const MODEL: &str = include_str!("git_model.fair");

/// The values of the model that each parameter takes, and each variable that a
/// fact binds to a type.
const TAKES: [(&str, &str); 37] = [
    ("content: T", "objects"),
    ("other ∈ T", "objects"),
    ("o: object_id", "ids"),
    ("other ∈ object_id", "ids"),
    ("id: object_id", "ids"),
    ("a: branch", "branches"),
    ("b: branch", "branches"),
    ("name: text", "names"),
    ("next: text", "names"),
    ("dir: text", "names"),
    ("step: text", "names"),
    ("a: C", "commits"),
    ("b: C", "commits"),
    ("c ∈ C", "commits"),
    ("from: C?", "maybe_ids"),
    ("to: C", "commits"),
    ("from: object_id", "commits"),
    ("to: object_id", "commits"),
    ("parents: list[C]", "parent_lists"),
    ("others ∈ list[C]", "parent_lists"),
    ("among: set[C]", "commit_sets(commits)"),
    ("held: H", "messages"),
    ("other ∈ H", "messages"),
    ("message: text", "messages"),
    ("files: list[F]", "patches"),
    ("others ∈ list[F]", "patches"),
    ("raw: text", "patch_texts"),
    ("r: ref", "refs"),
    ("a: ref", "refs"),
    ("b: ref", "refs"),
    ("expected_old: object_id?", "maybe_ids"),
    ("a_to: object_id", "[left, right]"),
    ("b_to: object_id", "[left, right]"),
    ("a_old: object_id?", "[none, start]"),
    ("b_old: object_id?", "[none, start]"),
    ("root: path", "folders"),
    ("common: path", "folders"),
];

/// What std.git says of one function or effect.
struct Stated<'t> {
    name: &'t str,
    /// Up to its first rule or attribute.
    head: &'t str,
    /// Its parameters, each with its type.
    params: Vec<&'t str>,
    /// The type of what it gives.
    gives: &'t str,
    has_body: bool,
    /// Each fact by its name, of `self` or `result`.
    facts: Vec<(&'t str, String)>,
}

impl<'t> Stated<'t> {
    fn of(block: &'t str) -> Stated<'t> {
        let under = ["\n  rule ", "\n  via "].map(|item| block.find(item));
        let (head, under) =
            block.split_at(under.into_iter().flatten().min().unwrap_or(block.len()));
        let (called, gives) = head.split_once(" → ").unwrap_or((head, "bool"));
        let (gives, contract) = gives.split_once(" ∈ ").unwrap_or((gives, ""));
        let (gives, body) = gives.split_once(" = ").unwrap_or((gives, ""));
        let params = called.split(['(', ')']).nth(1).unwrap_or_default();
        let mut facts = Vec::new();
        if let (true, Some((_, contract))) = (body.is_empty(), contract.split_once(" where ")) {
            facts.push(("its contract", contract.to_owned()));
        }
        let refined = gives.strip_prefix('(').and_then(|of| of.strip_suffix(')'));
        let gives = match refined.and_then(|of| of.split_once(" where ")) {
            Some((of, says)) => {
                facts.push(("its type", says.to_owned()));
                of
            }
            None => gives,
        };
        if under.contains("\n  via law") {
            facts.push(("its law", "result".to_owned()));
        }
        for rule in under.split("\n  rule ").skip(1) {
            let rule = rule.split("\n    via ").next().unwrap_or(rule);
            let Some((name, says)) = rule.split_once(" must ") else {
                continue;
            };
            let (when, then) = says.split_once("then ").expect("a rule says something");
            let then = then.replace(" := ", " = ");
            facts.push((
                name,
                match when.trim().strip_prefix("when ") {
                    Some(when) => format!("({when}) ⇒ ({then})"),
                    None => then,
                },
            ));
        }
        Stated {
            name: name_of(block),
            head,
            params: params
                .split(',')
                .map(str::trim)
                .filter(|param| !param.is_empty())
                .collect(),
            gives,
            has_body: !body.is_empty() || called.contains(") = "),
            facts,
        }
    }

    /// The parameters without their types.
    fn args(&self) -> String {
        let names = self
            .params
            .iter()
            .filter_map(|param| param.split(':').next());
        names.collect::<Vec<_>>().join(", ")
    }

    /// The design text of a const that says whether `fact` holds in the model at
    /// all that the parameters take.
    fn computed(&self, nth: usize, fact: &str) -> String {
        let args = self.args();
        let mut says = String::new();
        // The model has files of its own.
        for (word, after) in words(&fact.replace("store.kind(", "kind_at(")) {
            says.push_str(if ["self", "result"].contains(&word) {
                "it"
            } else {
                word
            });
            says.push_str(after);
        }
        for (bound, values) in TAKES.iter().filter(|(bound, _)| bound.contains('∈')) {
            let var = bound.split(" ∈ ").next().unwrap_or_default();
            for end in [" ", "\n"] {
                says = says.replace(&format!("{bound}{end}"), &format!("{var} ∈ {values}{end}"));
            }
        }
        // What an effect leaves in each place it writes.
        let (it, gives) = match self.head.split_once(") writes ") {
            Some((_, writes)) => {
                for of in writes
                    .split(", ")
                    .filter_map(|place| place.strip_suffix(".at"))
                {
                    let left = format!("{}_leaves_{of}({args}).at", self.name);
                    says = says.replace(&format!("{of}.at'"), &left);
                }
                ("true".to_owned(), "bool")
            }
            None if args.is_empty() => (self.name.to_owned(), self.gives),
            None => (format!("{}({args})", self.name), self.gives),
        };
        let each = self.params.iter().map(|param| {
            let takes = TAKES.iter().find(|(of, _)| of == param);
            let (_, values) = takes.unwrap_or_else(|| panic!("no values for `{param}`"));
            let (name, _) = param.split_once(": ").expect("a parameter has a type");
            format!("∀ {name} ∈ {values} · ")
        });
        let after = if args.is_empty() { "" } else { ", " };
        format!(
            "fn stated_{nth}({}{after}it: {gives}) → bool = ({says})\n\
             const holds_{nth}: bool = {}stated_{nth}({args}{after}{it})\n",
            self.params.join(", "),
            each.collect::<String>(),
        )
    }
}

/// The name of what `block` declares.
fn name_of(block: &str) -> &str {
    words(block).nth(1).map_or("", |(name, _)| name)
}

/// The declarations of `text`, each with what stands under it.
fn blocks(text: &str) -> Vec<&str> {
    let starts = text.match_indices('\n').map(|(at, _)| at + 1);
    let starts = starts.filter(|at| text[*at..].starts_with(char::is_alphabetic));
    let mut starts: Vec<usize> = starts.collect();
    starts.push(text.len());
    let block = |at: &[usize]| text[at[0]..at[1]].trim_end();
    starts.windows(2).map(block).collect()
}

/// The facts `git`, the text of std.git, states that do not hold in the model,
/// and the functions they are of that it does not answer.
fn not_met(git: &str) -> Vec<String> {
    let answered: BTreeSet<&str> = blocks(MODEL).into_iter().map(name_of).collect();
    let (mut uses, mut declared) = (String::new(), String::new());
    let (mut facts, mut wrong) = (BTreeMap::new(), Vec::new());
    for block in blocks(git) {
        let kind = words(block).next().map_or("", |(kind, _)| kind);
        match kind {
            "use" => writeln!(uses, "{block}").expect("a text"),
            "component" => {}
            "fn" | "effect" => {
                let stated = Stated::of(block);
                let own = stated.has_body && !answered.contains(stated.name);
                if own {
                    // The model declares the types a type parameter stands for.
                    let (generic, _) = stated.head.split_at(stated.head.find('(').unwrap_or(0));
                    let taken = generic.find('[').map_or("", |at| &generic[at..]);
                    writeln!(declared, "{}", stated.head.replacen(taken, "", 1)).expect("a text");
                } else if kind == "fn"
                    && !answered.contains(stated.name)
                    && !stated.facts.is_empty()
                {
                    wrong.push(format!("{}: the model has no answer", stated.name));
                    continue;
                }
                for (name, fact) in &stated.facts {
                    let nth = facts.len();
                    declared.push_str(&stated.computed(nth, fact));
                    facts.insert(format!("holds_{nth}"), format!("{}: {name}", stated.name));
                }
            }
            _ if answered.contains(name_of(block)) => {}
            _ => writeln!(declared, "{block}").expect("a text"),
        }
    }
    let model = MODEL
        .strip_prefix("# fair\n")
        .expect("the model is a design");
    let truths = truths(&format!("# fair\n{uses}{model}{declared}"), "holds_");
    assert_eq!(truths.len(), facts.len(), "each fact is computed");
    for (at, held) in truths {
        match held {
            Ok(true) => {}
            held => wrong.push(format!("{}: {held:?}", facts[&at])),
        }
    }
    wrong
}

fn std_git() -> String {
    let std = fair_deliver::fixture::std();
    let git = std.modules().find(|(module, _)| module.as_str() == "git");
    git.map(|(_, text)| text.to_owned()).expect("std has git")
}

#[test]
fn each_fact_std_states_of_git_holds_in_one_repository() {
    let wrong = not_met(&std_git());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_fact_the_repository_does_not_meet_is_found() {
    let merge_base = "fn merge_base[C](a: C, b: C) → C?\n";
    let planted = format!("{merge_base}  rule planted must when result = none then a = b\n");
    let git = std_git().replacen(merge_base, &planted, 1);
    assert_eq!(not_met(&git), ["merge_base: planted: Ok(false)"]);
}
