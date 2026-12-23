//! Findings and open items. Each is held under its key: a code, where it
//! is, and what there it is about. Two with one key are one. The sentence
//! shown is made from the typed parts, here and nowhere else.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use fair_base::{Cited, CitedText, DeclaredCode, NodePath, Severity};
use fair_deliver::{FindingCites, FindingWords};
use fair_lang_base::{Diagnosed, Diags, Message, Reported};
use fair_prove::Decided;
use fair_sema::model::handles::StepRef;

use crate::at::FoundAt;
use crate::awaiting::Awaits;

/// What a finding or an open item is, apart from every other.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct ModelKey {
    /// Its code.
    pub(crate) code: &'static DeclaredCode,
    /// Where it is.
    pub(crate) at: FoundAt,
}

/// The typed parts a finding's sentence is made from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Payload<'m> {
    /// What a stage's diagnostic says.
    Staged(Message),
    /// A goal and what was decided of it.
    Verdict(Box<Decided<'m>>),
    /// A goal not asked, as it rests on this error.
    Unasked {
        step: Option<StepRef<'m>>,
        error: Reported,
    },
    /// What a check computes and finds itself, in its own words.
    Computed(CitedText<FindingCites>),
}

/// A check's enum of findings: each variant's code, and its words, which
/// its table writes.
pub(crate) trait Found: fair_base::TypedText<Ref = FindingCites> {
    /// The code of the variant.
    fn code(&self) -> &'static DeclaredCode;

    /// The severity a graded code weighs it at, none for its code's own.
    fn grade(&self) -> Option<Severity> {
        None
    }
}

/// What is found under a key: each distinct thing found there, in the
/// order found, at the gravest severity of them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct ModelFinding<'m> {
    severity: Severity,
    pub(crate) payloads: Vec<Payload<'m>>,
}

impl<'m> ModelFinding<'m> {
    /// What a finding of `code` found, `grade` the grade of the rule it
    /// breaks, or the check's own, where one grades it: the one place a
    /// check's finding is weighed, by its code's declaration.
    pub(crate) fn new(
        code: &'static DeclaredCode,
        grade: Option<Severity>,
        payload: Payload<'m>,
    ) -> ModelFinding<'m> {
        ModelFinding {
            severity: code.weigh(grade),
            payloads: vec![payload],
        }
    }

    /// How much it matters.
    #[must_use]
    pub(crate) const fn severity(&self) -> Severity {
        self.severity
    }

    /// The sentence shown, with the names `layer` gives: one sentence
    /// for each thing found under the key.
    #[must_use]
    pub(crate) fn message(&self) -> FindingWords {
        let mut said = CitedText::<FindingCites>::new();
        for (at, payload) in self.payloads.iter().enumerate() {
            if at > 0 {
                said = said.text("; ");
            }
            said = said.then(&payload.message());
        }
        fair_base::said!(said)
    }
}

impl Payload<'_> {
    /// The sentence it makes, with the names `layer` gives.
    fn message(&self) -> CitedText<FindingCites> {
        match self {
            Payload::Staged(said) => CitedText::new().then(said),
            Payload::Computed(found) => found.clone(),
            Payload::Verdict(decided) => CitedText::new().then(&decided.words()),
            Payload::Unasked { step, error } => {
                let said = match step {
                    Some(step) => CitedText::new()
                        .text("not asked on ")
                        .then(&step.said_of_machine())
                        .text(", as it rests on an error: "),
                    None => CitedText::new().text("not asked, as it rests on an error: "),
                };
                (Diags::of(error).into_iter()).fold(said, |said, diag| said.then(diag.what()))
            }
        }
    }
}

/// Why something is still open.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum OpenWhy<'m> {
    /// A goal the prover did not decide.
    Undecided(Box<Decided<'m>>),
    /// A goal the solver proved from this law of the design, which does
    /// not hold or is not decided itself.
    RestsOn(NodePath),
}

impl OpenWhy<'_> {
    /// What it waits on.
    const fn awaits(&self) -> Awaits {
        match self {
            OpenWhy::Undecided(_) => Awaits::Decision,
            OpenWhy::RestsOn(_) => Awaits::Law,
        }
    }

    /// The sentence shown, with the names `layer` gives.
    fn message(&self) -> CitedText<Cited> {
        match self {
            OpenWhy::Undecided(decided) => decided.words(),
            OpenWhy::RestsOn(law) => (CitedText::new().text("proved from "))
                .cite(law.clone())
                .text(", a law of the design that is not proved itself"),
        }
    }
}

/// What is open under a key: each distinct reason, in the order found.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct ModelOpen<'m> {
    whys: Vec<OpenWhy<'m>>,
}

impl<'m> ModelOpen<'m> {
    pub(crate) fn new(why: OpenWhy<'m>) -> ModelOpen<'m> {
        ModelOpen { whys: vec![why] }
    }

    /// What it is shown as waiting on: the first of its reasons' waits that
    /// is no decision, else a decision.
    pub(crate) fn awaits(&self) -> Awaits {
        (self.whys.iter().map(OpenWhy::awaits))
            .find(|awaits| !awaits.is_decision())
            .unwrap_or(Awaits::Decision)
    }

    /// The sentence shown, with the names `layer` gives: one sentence for
    /// each reason.
    #[must_use]
    pub(crate) fn message(&self) -> CitedText<Cited> {
        let mut said = CitedText::new();
        for (at, why) in self.whys.iter().enumerate() {
            if at > 0 {
                said = said.text("; ");
            }
            said = said.then(&why.message());
        }
        said
    }
}

/// What two things under one key become.
pub(crate) trait Merge {
    /// Takes `other`, which has the same key.
    fn merge(&mut self, other: Self);
}

impl Merge for ModelFinding<'_> {
    /// What both found, each once, at the graver severity.
    fn merge(&mut self, other: Self) {
        self.severity = self.severity.min(other.severity);
        for payload in other.payloads {
            if !self.payloads.contains(&payload) {
                self.payloads.push(payload);
            }
        }
    }
}

impl Merge for ModelOpen<'_> {
    /// Each reason of both, once.
    fn merge(&mut self, other: Self) {
        for why in other.whys {
            if !self.whys.contains(&why) {
                self.whys.push(why);
            }
        }
    }
}

/// Things by key, each key once, in the order of the keys. Only the
/// diagnostics a layer holds, a check's sink and the ledger put one in.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Merged<T> {
    by_key: BTreeMap<ModelKey, T>,
}

/// The findings of a run.
pub(crate) type Findings<'m> = Merged<ModelFinding<'m>>;

/// The open items of a run.
pub(crate) type OpenItems<'m> = Merged<ModelOpen<'m>>;

impl<T> Default for Merged<T> {
    fn default() -> Merged<T> {
        Merged {
            by_key: BTreeMap::new(),
        }
    }
}

impl<T> Merged<T> {
    /// Puts `item` under `key`, merged into what is there.
    pub(crate) fn put(&mut self, key: ModelKey, item: T)
    where
        T: Merge,
    {
        match self.by_key.entry(key) {
            Entry::Vacant(slot) => {
                slot.insert(item);
            }
            Entry::Occupied(mut slot) => slot.get_mut().merge(item),
        }
    }
}

impl<'m> Findings<'m> {
    /// Every diagnostic `layer`'s stages hold, each once, as a finding
    /// keyed and placed by the diagnostic's own data.
    pub(crate) fn staged(layer: &(impl Diagnosed + ?Sized)) -> Findings<'m> {
        let mut findings = Findings::default();
        for diag in Diags::of(layer) {
            let payload = Payload::Staged(diag.what().clone());
            let key = ModelKey {
                code: diag.code(),
                at: FoundAt::Staged(diag.at()),
            };
            findings.put(key, ModelFinding::new(diag.code(), None, payload));
        }
        findings
    }
}

impl<T> Merged<T> {
    /// Each with its key, in the order of the keys.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&ModelKey, &T)> {
        self.by_key.iter()
    }
}
