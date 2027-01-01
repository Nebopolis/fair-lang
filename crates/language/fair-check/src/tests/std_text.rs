//! Std's own text, checked once as a layer of its own over the shipped
//! library and the language's test kinds of deliverable: a design's check asks
//! nothing of it.

use crate::any_size::AnySize;
use crate::at::FoundAt;
use crate::finding::{Findings, OpenItems};
use crate::items::CheckRoles;
use crate::tests::Design;
use fair_core::question::{self, Asked};
use fair_form::{JsonLine, Whole};
use fair_prove::{CanGive, Decision, Goal, Prover};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Declared, kind};
use fair_syntax::NodeRef;
use std::collections::BTreeSet;
use std::sync::LazyLock;

/// The path of what `node` of `model` declares, none where it declares nothing.
fn declared_path(model: &Modelled, node: NodeRef) -> Option<String> {
    Some(model.declared_at(node)?.path().to_string())
}

/// The part of the goals that those about the declaration `path` are in.
fn part_of(path: &str) -> usize {
    let mixed = |sum: usize, byte| sum.wrapping_mul(31).wrapping_add(usize::from(byte));
    path.bytes().fold(0, mixed) % PARTS
}

/// Decides the goals of the part `nth`: each holds, here or by a proof in `lean/`.
fn holds(nth: usize) {
    let interpreted = fair_deliver::fixture::std().interpreted();
    let model = interpreted.model();
    let roles = CheckRoles::find(model).expect("std holds what the checks read");
    let is_here = |node| part_of(&declared_path(model, node).unwrap_or_default()) == nth;
    let ledger = crate::run::over_std(interpreted, roles, &is_here);
    let mut ledger_findings = Findings::default();
    ledger.render(&mut ledger_findings, &mut OpenItems::default());
    let mut failing: Vec<String> = (ledger_findings.iter())
        .map(|(key, _)| {
            let declared = match &key.at {
                FoundAt::Node(about) => declared_path(model, about.node),
                FoundAt::Staged(_) => None,
            };
            let at = declared.unwrap_or_else(|| format!("{:?}", key.at));
            format!("{at} {}", key.code)
        })
        .collect();
    failing.retain(|said| {
        let undecided = said.strip_suffix(" steps.undecided");
        !undecided.is_some_and(is_shown_in_lean)
    });
    failing.sort_unstable();
    assert!(!ledger.rows().is_empty(), "std's text asks goals");
    assert_eq!(failing, Vec::<String>::new());
}

/// One test for each part of the goals, so that they run at once.
macro_rules! in_parts {
    ($($part:ident = $nth:literal),+ $(,)?) => {
        const PARTS: usize = [$($nth),+].len();

        /// No part is left out: each number below [`PARTS`] has its test.
        const _: () = {
            let mut below = 0;
            $(
                assert!($nth == below);
                below += 1;
            )+
            assert!(below == PARTS);
        };

        mod every_goal_about_std_s_own_text_holds {
            $(
                #[test]
                fn $part() {
                    super::holds($nth);
                }
            )+
        }
    };
}

in_parts! {
    part_0 = 0,
    part_1 = 1,
    part_2 = 2,
    part_3 = 3,
    part_4 = 4,
    part_5 = 5,
    part_6 = 6,
    part_7 = 7,
    part_8 = 8,
    part_9 = 9,
    part_10 = 10,
    part_11 = 11,
}

/// `text`, the module `module` of std, read as a design: the check compares what
/// functions state of one another where a design declares them. What the check
/// computes itself is there a function with a contract alone. One that states
/// nothing is std's own, unless it is of a type that the module declares.
fn as_a_design(module: &str, text: &str) -> Design {
    let words = |line| str::split(line, |c: char| !c.is_alphanumeric() && c != '_');
    let types =
        (text.lines()).filter(|line| ["record ", "type "].iter().any(|k| line.starts_with(k)));
    let types: Vec<&str> = types.filter_map(|line| words(line).nth(1)).collect();
    let (mut computed, mut declared) = (Vec::new(), Vec::new());
    let mut lines = text.lines().skip(1).peekable();
    while let Some(line) = lines.next() {
        let given = lines.next_if(|next| next.trim_start().starts_with("given "));
        let states_nothing = line.starts_with("fn ") && !line.contains(" ∈ ");
        if given.is_some() && states_nothing && !words(line).any(|word| types.contains(&word)) {
            computed.extend(words(line).nth(1));
        } else {
            declared.push(line);
        }
    }
    let uses = format!("use std.{module} {{ {} }}", computed.join(", "));
    if !computed.is_empty() {
        declared.insert(0, &uses);
    }
    Design::load(&declared.join("\n"))
}

/// Each function of `design` with no body, with what is found of whether some
/// value meets all that is stated of it.
fn answered(design: &Design) -> Vec<(String, Decision)> {
    let within = design.interpreted();
    let prover = Prover::over(within).shown_by(AnySize::over(within));
    let functions = (design.modelled()).declared_by_design::<kind::CallableDecl>();
    let stated = functions.filter(Declared::is_stated_alone);
    let decided = stated.map(|of| {
        // One that rests on an error is not shown either.
        let decided = prover.decide(Goal::from(CanGive::all(of)));
        let decision = decided.map_or(Decision::Undecided, |decided| decided.decision());
        (of.name().to_string(), decision)
    });
    decided.collect()
}

/// Each function of `design` with no body of which every statement, its contract and each
/// rule under it, is a fact of the outside world, whose source answers for it.
fn of_the_outside(design: &Design) -> BTreeSet<String> {
    let model = design.modelled();
    let fact = (model.fact_mark()).expect("std declares the mark of a fact");
    let functions = model.declared_by_design::<kind::CallableDecl>();
    let stated = functions.filter(Declared::is_stated_alone);
    let outside = stated.filter(|of| {
        let of_a_refined_type =
            (of.as_kind::<kind::Fn>()).is_some_and(|function| function.result_refined());
        let has_a_contract = of.view().is_some() || of_a_refined_type;
        let mut rules = (model.declared::<kind::Rule>())
            .filter(|rule| (rule.callable()).is_some_and(|under| under.sym() == of.sym()));
        (!has_a_contract || of.carries(fact)) && rules.all(|rule| rule.is_assumed())
    });
    outside.map(|of| of.name().to_string()).collect()
}

/// Whether `lean/` proves the rule at `path`, or what std states of the function there. It
/// proves what `lean/std.json` holds, so nothing where std states something else today.
fn is_shown_in_lean(path: &str) -> bool {
    static SHOWN: LazyLock<Vec<question::Goal>> = LazyLock::new(|| {
        let mut recorder = fair_core::Recorder::over(fair_deliver::fixture::std().interpreted());
        recorder.std_laws();
        let stated = recorder.recorded();
        let proved = include_str!("../../../../../lean/std.json");
        let is_today_s = Whole::printed(&JsonLine(&stated)).0 == proved;
        if is_today_s { stated.goals } else { Vec::new() }
    });
    let promise = format!("promise({path}) ");
    SHOWN.iter().any(|goal| match (&goal.asked, &*goal.form) {
        (Asked::Questions { .. }, "rule") => goal.about == path,
        (Asked::Questions { each }, "promises") => (each.iter())
            .flat_map(|question| &question.shares)
            .any(|name| name.starts_with(&promise)),
        _ => false,
    })
}

#[test]
fn some_answer_meets_all_that_std_states_of_each_function_with_no_body() {
    let mut unsettled = Vec::new();
    // Core declares the types that every design is read by.
    let modules = fair_deliver::fixture::std().modules();
    for (module, text) in modules.filter(|(module, _)| module.as_str() != "core") {
        let design = as_a_design(module.as_str(), text);
        let outside = of_the_outside(&design);
        for (function, decision) in answered(&design) {
            assert_ne!(decision, Decision::Breaks, "std.{module}.{function}");
            let path = format!("std.{module}.{function}");
            let is_settled = decision == Decision::Holds
                || outside.contains(&function)
                || is_shown_in_lean(&path);
            if !is_settled {
                unsettled.push(path);
            }
        }
    }
    unsettled.sort_unstable();
    assert_eq!(unsettled, Vec::<String>::new());
}

#[test]
fn a_function_is_of_the_outside_only_where_each_statement_of_it_is_a_fact() {
    let design = Design::load(
        "\
use std.observed { fact, outside }
component git via outside { version = \"2.23\" }
fn told(n: int) → int ∈ int where self ≥ n
  via fact { of = git, source = \"git(1)\" }
  rule and_more must then result ≠ 7
    via fact { of = git, source = \"git(1)\" }
fn ruled(n: int) → int
  rule told must then result ≥ n
    via fact { of = git, source = \"git(1)\" }
fn own_contract(n: int) → int ∈ int where self ≥ n
  rule told must then result ≠ 7
    via fact { of = git, source = \"git(1)\" }
fn own_type(n: int) → (int where self ≥ 0)
  rule told must then result ≠ 7
    via fact { of = git, source = \"git(1)\" }
fn own_rule(n: int) → int ∈ int where self ≥ n
  via fact { of = git, source = \"git(1)\" }
  rule own must then result ≠ 7
",
    );
    let outside = of_the_outside(&design);
    assert_eq!(
        outside,
        BTreeSet::from(["ruled", "told"].map(str::to_owned))
    );
}

#[test]
fn a_fact_of_std_that_another_contradicts_is_found() {
    let modules = fair_deliver::fixture::std().modules();
    let text = modules
        .filter(|(module, _)| module.as_str() == "formats")
        .map(|(_, text)| text);
    let planted = "  rule planted must then result = none";
    let text: String = text.chain([planted]).collect();
    let found = answered(&as_a_design("formats", &text));
    assert!(
        found.contains(&("utf8_text".to_owned(), Decision::Breaks)),
        "{found:?}"
    );
}

#[test]
fn every_body_of_std_elaborates_without_error() {
    let model = fair_deliver::fixture::std().interpreted().model();
    let findings = Findings::staged(model);
    let errors: Vec<String> = findings
        .iter()
        .map(|(key, finding)| format!("{} {:?}: {:?}", key.code, key.at, finding.message()))
        .collect();
    assert_eq!(errors, Vec::<String>::new());
}
