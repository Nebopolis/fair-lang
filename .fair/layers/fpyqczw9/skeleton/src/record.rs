//! A design's questions, gathered goal by goal, with the families, the
//! functions and the machines they read held once each.

use std::collections::BTreeMap;

use fair_base::{Digest, Plainly, Word as _};
use fair_interp::interp::handles::Given;
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::interp::session::{Interpreting, OverDesign, Trusted};
use fair_interp::interp::theory::Theory as _;
use fair_names::symbols::{Callable, Group as _};
use fair_prove::{Asks, Followed, Part, Reach, Stated};
use fair_sema::model::handles::MachineRef;
use fair_value::EvalValue;

use crate::question::{
    Asked, AtState, Case, Fact, Family, Function, Goal, Machine, Question, Questions, Shared,
};
use crate::write::{Writer, Written};

/// Where a goal stands in its design, in a reader's words.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Place {
    /// What it is about.
    pub about: String,
    /// The file and the line it is about.
    pub at: String,
    /// The word of its form.
    pub form: String,
    /// The step it is asked across, where it is one's.
    pub step: Option<String>,
}

/// The questions of one design, as its goals are written.
pub struct Recorder<'m> {
    within: &'m Interpreted,
    tables: Tables<'m>,
    machines: BTreeMap<String, Machine>,
    goals: Vec<Goal>,
}

/// What questions share: each family, function and fact, by its name.
#[derive(Default)]
struct Tables<'m> {
    families: BTreeMap<String, Family>,
    functions: BTreeMap<String, Function>,
    facts: BTreeMap<String, Fact>,
    /// The names two questions gave two functions or two facts, of which the
    /// first keeps its.
    clashes: Vec<String>,
    /// What each fact is of, by the name it comes from.
    sources: BTreeMap<String, Given<'m>>,
}

/// Holds `one` in `table` by `name`, or notes in `clashes` that the table
/// holds another.
fn hold<T: PartialEq>(
    table: &mut BTreeMap<String, T>,
    clashes: &mut Vec<String>,
    name: &str,
    one: T,
) {
    todo!()
}

/// A question stated to a writer.
type Told<'m> = fair_prove::Question<Writer<'m>, Written>;

impl<'m> Tables<'m> {
    /// The question `told`, or why it is not written.
    fn question(&mut self, told: Told<'m>) -> Result<Question, String> {
        todo!()
    }

    /// None or the one question `told`, or why it is not written.
    fn maybe(&mut self, told: Option<Told<'m>>) -> Result<Vec<Question>, String> {
        todo!()
    }

    fn at_states(
        &mut self,
        states: Vec<fair_prove::AtState<'m, Writer<'m>, Written>>,
    ) -> Result<Vec<AtState>, String> {
        todo!()
    }

    /// The states `followed` starts in and its cases, or why one of its
    /// questions is not written.
    fn followed(
        &mut self,
        followed: Followed<'m, Writer<'m>, Written>,
    ) -> Result<(Vec<AtState>, Vec<Case>), String> {
        todo!()
    }
}

impl<'m> Recorder<'m> {
    /// A recorder of the goals asked of the design `within` interprets.
    #[must_use]
    pub fn over(within: &'m Interpreted) -> Recorder<'m> {
        todo!()
    }

    /// Writes the goal `goal`, which stands at `place`.
    pub fn goal(&mut self, goal: &fair_prove::Goal<'m>, place: Place) {
        todo!()
    }

    /// Writes a goal whose answer is known: that each of `calls` of `of`, at
    /// its arguments, gives the value that evaluation computed.
    pub fn calls(&mut self, of: Callable, calls: &[(Vec<EvalValue>, EvalValue)]) {
        todo!()
    }

    /// Writes the laws of std a goal may be given, each a fact that a claim
    /// which is true is given.
    pub fn std_laws(&mut self) {
        todo!()
    }

    /// Writes the goal `about` whose claim is known to hold, as the one
    /// question `form`.
    fn known(&mut self, about: String, form: &str, domain: Writer<'m>, claim: Written) {
        todo!()
    }

    /// The name of `machine`, which is written once.
    fn machine(&mut self, machine: MachineRef<'m>) -> String {
        todo!()
    }

    /// What each fact of the questions is of, by the name it comes from.
    #[must_use]
    pub const fn sources(&self) -> &BTreeMap<String, Given<'m>> {
        todo!()
    }

    /// The design's questions, with what they read.
    #[must_use]
    pub fn recorded(self) -> Questions {
        todo!()
    }
}
