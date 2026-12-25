//! Data: records, optionals, sums and variants that carry fields. A value
//! of a data sort is of one variant, which its tag gives where the sort has
//! more than one, and it is one with another value exactly where the two
//! are of one variant and each field of it gives one value at both. A
//! value made of fields reads those fields and that tag. A model that holds
//! two values of such a sort apart where both agree and the question reads
//! both is none, and the theory states, of the two terms, that agreeing
//! fields make them one value.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::answer::{Checked, Limit, Unanswered, Unknown};
use crate::axiom::{Axiom, DataRank, Holder, SubtermStep};
use crate::extensional::{Alike, Extensional};
use crate::model::{Eval, Reader, Reads, Valuation};
use crate::store::head::{MakeHead, SeqOp, Symbol};
use crate::store::sort::held::{AnySort, Data, FnSym, Sort};
use crate::store::sort::{SortForm, TermId};
use crate::store::term::Store;
use crate::store::value::Value;
use crate::theory::{Enters, Refines};

/// A constructed data term recorded so model confirmation can check that its
/// tag and fields in the model match what it was built from.
struct MadeTerm {
    made: TermId,
    head: MakeHead,
    fields: Box<[TermId]>,
}

/// Where a model's constructed data values disagree with their arguments.
pub(crate) enum BrokenMade {
    /// A constructed data value whose model getter differs from its field.
    Field {
        made: TermId,
        getter: FnSym,
        field: TermId,
    },
    /// A constructed data value whose model tag differs from its variant.
    Tag { made: TermId, head: MakeHead },
}

/// Where a model's data values violate extensionality or acyclicity.
pub(crate) enum DataDiffers {
    /// Two data values of one sort the model holds apart whose readings agree.
    Alike(Alike),
    /// One subterm edge participating in a cycle of data values in the model.
    Cycle(CycleEdge),
}

/// One parent-to-child data edge participating in a cycle in a candidate model.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct CycleEdge {
    parent: TermId,
    variant: usize,
    getter: FnSym,
    step: CycleStep,
    child_sort: Sort,
}

/// How the child data value is reached from the field returned by `getter`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum CycleStep {
    Direct,
    SeqAt(Holder),
    SetMember(TermId),
    MapKey(TermId),
    MapValue(TermId),
}

/// Records with at most this many fields tie all fields eagerly on construction;
/// larger records tie only fields whose getters enter the tree (or disagree in a model).
const EAGER_MADE_FIELDS: usize = 4;

/// The terms of data sorts the theory states facts of.
#[derive(Default)]
pub(crate) struct DataTheory {
    /// The facts of the values made of fields that entered, not yet
    /// stated.
    unstated: Vec<Axiom>,
    /// Every constructed data term in the tree.
    made: Vec<MadeTerm>,
    /// Indices into `made` grouped by constructed data sort.
    made_by_sort: HashMap<AnySort, Vec<usize>>,
    /// Field getter symbols that have entered the tree.
    getters_seen: HashSet<FnSym>,
    /// `(made, field_index)` pairs whose tying axiom has already been emitted.
    tied_fields: HashSet<(TermId, usize)>,
    tied: Extensional,
    /// Lazy integer rank function per data sort, created only when a cycle is met.
    ranks: HashMap<Sort, FnSym>,
    /// Cycle edges for which a rank axiom has already been stated.
    ranked: HashSet<CycleEdge>,
}

impl DataTheory {
    /// Any constructed data term the question reads whose model tag or
    /// field getter disagrees with the arguments it was built from.
    pub(crate) fn broken_made<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        model: &Valuation,
        reads: &Reads,
    ) -> Result<Vec<BrokenMade>, Unanswered> {
        todo!()
    }

    /// Converts broken constructor readings into tying axioms.
    pub(crate) fn made_lemmas(broken: Vec<BrokenMade>) -> Vec<Axiom> {
        todo!()
    }

    /// Pairs of data terms previously tied by [`Axiom::Extensional`].
    pub(crate) fn extensional_pairs(&self) -> impl Iterator<Item = Alike> + '_ {
        todo!()
    }

    /// Whether any read extensional pair `(a, b)` in distinct equality classes
    /// still evaluates to structurally identical `Data` values (e.g. when a
    /// `Seq`/`Set`/`Map` field split in `Equality` has not yet materialized
    /// distinct collection values).
    pub(crate) fn has_collapsed_extensional<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        model: &Valuation,
        reads: &Reads,
    ) -> Result<bool, Unanswered> {
        todo!()
    }

    /// Returns the integer rank function for `sort`, declaring it lazily on first use.
    fn rank<K: Clone + Eq + Hash>(&mut self, store: &mut Store<K>, sort: Sort) -> FnSym {
        todo!()
    }
}

/// Term lookups built once per candidate model for data cycle detection.
struct CycleIndex {
    by_value: HashMap<(Sort, Value), TermId>,
    data_nodes: Vec<(Sort, Value, TermId)>,
    node_index: HashMap<(Sort, Value), usize>,
    getter_args: HashMap<(FnSym, Value), TermId>,
    seq_places: HashMap<(Sort, Value, usize), TermId>,
}

impl CycleIndex {
    fn build<K: Clone + Eq + Hash>(
        store: &Store<K>,
        held: &Reader<'_, K>,
    ) -> Result<Self, Unanswered> {
        todo!()
    }

    fn edges_for<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        model: &Valuation,
        sort: Sort,
        value: &Value,
        rep: TermId,
    ) -> Vec<(usize, CycleEdge)> {
        todo!()
    }

    fn collect_field_edges<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        (parent, variant, getter): (TermId, usize, FnSym),
        (field_sort, field_val): (Sort, &Value),
        edges: &mut Vec<(usize, CycleEdge)>,
    ) {
        todo!()
    }

    fn collect_map_edges<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        (parent, variant, getter): (TermId, usize, FnSym),
        map_sort: crate::store::sort::held::MapSort,
        pairs: &std::collections::BTreeMap<Value, Value>,
        edges: &mut Vec<(usize, CycleEdge)>,
    ) {
        todo!()
    }
}

/// Finds all edges participating in cycles among data values in `model`.
fn cyclic_edges<K: Clone + Eq + Hash>(
    store: &Store<K>,
    held: &Reader<'_, K>,
    model: &Valuation,
) -> Result<Vec<CycleEdge>, Unanswered> {
    todo!()
}

/// What a value of a data sort reads as: its tag, where the sort has one,
/// and the place of the variant it picks with each field of that variant,
/// each by its function.
pub(crate) struct DataReading {
    pub(crate) tag: Option<(FnSym, Value)>,
    pub(crate) variant: Option<(usize, Vec<(FnSym, Value)>)>,
}

impl DataReading {
    /// The tag, then each field.
    pub(crate) fn each(self) -> impl Iterator<Item = (FnSym, Value)> {
        todo!()
    }
}

impl Data {
    /// What a value reads as, by `row`, the value a function gives at it.
    pub(crate) fn reading(&self, mut row: impl FnMut(FnSym) -> Value) -> DataReading {
        todo!()
    }
}

/// A value made of fields reads them.
impl Enters for DataTheory {
    fn leaf<K: Clone + Eq + Hash>(&mut self, _: &Store<K>, _: TermId) {
        todo!()
    }

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        todo!()
    }

    fn axioms<K: Clone + Eq + Hash>(&mut self, _: &mut Store<K>) -> Checked<Vec<Axiom>> {
        todo!()
    }
}

impl Refines for DataTheory {
    type Differs = DataDiffers;

    const ENDS: Unanswered = Unanswered::Withheld(Unknown::limit(Limit::Instances));

    const BINDS: bool = true;

    /// Two values of one data sort the question reads that the model holds
    /// apart whose readings agree, or edges from a read value of a cycle
    /// among data values in the model.
    fn differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        model: &Valuation,
    ) -> Result<Vec<DataDiffers>, Unanswered> {
        todo!()
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        differs: DataDiffers,
    ) -> Result<Vec<Axiom>, Unanswered> {
        todo!()
    }
}
