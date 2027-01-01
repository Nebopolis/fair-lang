//! What the checks find in designs read over std as it ships, one file each.

#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

mod attrs;
mod binders;
mod c6_paths;
mod contracts;
mod cost;
mod cuts;
mod ends;
mod eval;
mod every;
mod facts;
mod flows;
mod functions;
mod given;
mod laws;
mod listed;
mod load;
mod lone;
mod machines;
mod met;
mod named;
mod orders;
mod parameters;
mod passes;
mod queries;
mod served;
mod shapes;
mod small;
mod solve;
mod std_text;
mod steps;
mod surface;
mod type_tests;
mod unread;
mod writes;

use crate::ledger::{Ledger, Outcome, Row};
use fair_deliver::Deliverables;
use fair_interp::interp::interpreted::Interpreted;
use fair_lang_base::Diags;
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Declared, Kind};

pub(crate) use crate::ModelCheck;
pub(crate) use crate::oblige::Goal;
pub(crate) use fair_prove::{Decided, Decision};

/// The declaration of kind `K` whose path is `path`, or a path that ends in it.
pub(crate) fn find<'m, K: Kind>(modelled: &'m Modelled, path: &str) -> Declared<'m, K> {
    let tail = format!(".{path}");
    let found = modelled.declared::<K>().find(|declared| {
        let shown = declared.path().to_string();
        shown == path || shown.ends_with(&tail)
    });
    found.unwrap_or_else(|| panic!("no {path} in the design"))
}

/// What was decided of each row that asks `want`.
pub(crate) fn decided_of<'c, 'm>(ledger: &'c Ledger<'m>, want: &Goal<'m>) -> Vec<&'c Decided<'m>> {
    let rows = ledger.rows().iter();
    let asked = rows.filter_map(|row| match row.outcome() {
        Outcome::Asked { decided, .. } if decided.goal() == want => Some(decided),
        Outcome::Asked { .. } | Outcome::Held { .. } | Outcome::NotAsked(_) => None,
    });
    asked.collect()
}

/// What the tests read of a decision, whatever was decided.
pub(crate) trait Read<'m> {
    /// The sentence that shows its goal breaks, where it breaks, each design
    /// name as its cited path.
    fn shown(&self) -> Option<String>;
}

impl<'m> Read<'m> for Decided<'m> {
    fn shown(&self) -> Option<String> {
        (self.decision() == Decision::Breaks).then(|| fair_base::Plainly(&self.words()).to_string())
    }
}

/// One file of a design, `a/x.fair`, modelled over std with its delivered stage.
pub(crate) struct Design {
    delivered: fair_deliver::DeliveredDesign,
}

impl Design {
    /// `text`, after the file's first line, as the design.
    pub(crate) fn load(text: &str) -> Design {
        Self::load_files(&[("a/x.fair", text)])
    }

    /// Multiple files of a design, each with `# fair` prepended.
    pub(crate) fn load_files(files: &[(&str, &str)]) -> Design {
        let texts: Vec<(&str, String)> = files
            .iter()
            .map(|(path, text)| (*path, format!("# fair\n{text}")))
            .collect();
        let refs: Vec<(&str, &str)> = texts
            .iter()
            .map(|(path, text)| (*path, text.as_str()))
            .collect();
        let read = fair_deliver::fixture::design(&refs);
        let deliverables = std::sync::Arc::new(Deliverables::default());
        let delivered = fair_deliver::DeliveredDesign::new(&read.interpreted, deliverables);
        Design { delivered }
    }

    pub(crate) fn modelled(&self) -> &Modelled {
        self.delivered.interpreted().model()
    }

    /// The design with std's natives and its deliverables.
    pub(crate) fn interpreted(&self) -> &Interpreted {
        self.delivered.interpreted()
    }

    /// The design checked, with no kind of deliverable and none declared.
    pub(crate) fn checked(&self) -> ModelCheck<'_, fair_deliver::DeliveredDesign> {
        crate::check(&self.delivered).expect("std holds what the checks read")
    }

    /// The design checked, each goal in as much solver work as `work`.
    pub(crate) fn checked_in(
        &self,
        work: std::num::NonZeroU64,
    ) -> ModelCheck<'_, fair_deliver::DeliveredDesign> {
        let limits = crate::ProverLimits::defaults().with_work_budget(work);
        crate::check_with_limits(&self.delivered, limits, crate::run::one_by_one)
            .expect("std holds what the checks read")
    }

    pub(crate) fn diags(&self) -> Diags<'_> {
        Diags::of(self.modelled())
    }
}

struct CitedNodes(Vec<String>);

impl fair_base::Render<fair_deliver::FindingCites> for CitedNodes {
    fn text(&mut self, _text: &str) -> std::fmt::Result {
        Ok(())
    }

    fn reference(&mut self, to: &fair_deliver::FindingCites) -> std::fmt::Result {
        use fair_base::Citation as _;
        if to.kind().to_string() == "node" {
            self.0.push(to.to_string());
        }
        Ok(())
    }
}

fn cited_nodes(words: &fair_deliver::FindingWords) -> Vec<String> {
    use fair_base::TypedText as _;
    let mut found = CitedNodes(Vec::new());
    words
        .render(&mut found)
        .expect("collecting citations never fails");
    found.0
}

#[test]
fn staged_diagnostic_cites_design_names_in_finding_words() {
    let design = Design::load("type id\nfn bare(v: id) → text = v\n");
    let checked = design.checked();
    let findings: Vec<_> = checked.findings().collect();
    let [finding] = findings.as_slice() else {
        panic!("expected one finding, got {}", findings.len());
    };
    assert_eq!(cited_nodes(&finding.message()), ["a.id"]);
}

#[test]
fn type_witness_cites_design_names_in_finding_words() {
    let design = Design::load(
        "record box {}\n\
         type is_int = TYPE where self = int\n\
         const bad: is_int = box\n",
    );
    let checked = design.checked();
    let cited: Vec<String> = checked
        .findings()
        .flat_map(|finding| cited_nodes(&finding.message()))
        .collect();
    assert!(
        cited.iter().any(|path| path == "a.box"),
        "expected witness to cite `a.box`, got {cited:?}"
    );
}
