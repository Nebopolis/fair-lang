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
        let mut eval = Eval::new(store, model);
        let mut out = Vec::new();
        for MadeTerm { made, head, fields } in &self.made {
            if !reads.term(*made) {
                continue;
            }
            let Some(data) = store.data(store.sort(*made)) else {
                continue;
            };
            let value = eval.value(*made)?;
            if let Some(tag) = data.tag() {
                let got_tag = model.applied(store, tag, std::slice::from_ref(&value));
                if data.place(Some(&got_tag)) != Some(head.place) {
                    out.push(BrokenMade::Tag {
                        made: *made,
                        head: *head,
                    });
                }
            }
            let Some(getters) = data.variants().get(head.place) else {
                continue;
            };
            for (&getter, &field) in getters.iter().zip(fields.iter()) {
                let got = model.applied(store, getter, std::slice::from_ref(&value));
                let want = eval.value(field)?;
                if got != want {
                    out.push(BrokenMade::Field {
                        made: *made,
                        getter,
                        field,
                    });
                }
            }
        }
        Ok(out)
    }

    /// Converts broken constructor readings into tying axioms.
    pub(crate) fn made_lemmas(broken: Vec<BrokenMade>) -> Vec<Axiom> {
        let mut out = Vec::with_capacity(broken.len());
        for one in broken {
            match one {
                BrokenMade::Field {
                    made,
                    getter,
                    field,
                } => out.push(Axiom::MadeField {
                    made,
                    getter,
                    field,
                }),
                BrokenMade::Tag { made, head } => out.push(Axiom::Made {
                    made,
                    head,
                    fields: Box::new([]),
                }),
            }
        }
        out
    }

    /// The facts of the data terms the question reads that the model holds
    /// apart and that are one value however far down they are read. Their own
    /// fields may be told apart by data in them alone, which has no term yet.
    pub(crate) fn alike_whole<K: Clone + Eq + Hash>(
        &mut self,
        store: &Store<K>,
        model: &Valuation,
        reads: &Reads,
        mut terms: Vec<TermId>,
    ) -> Result<Vec<Axiom>, Unanswered> {
        terms.retain(|t| reads.term(*t) && store.data(store.sort(*t)).is_some());
        terms.sort_unstable();
        let mut eval = Eval::new(store, model);
        let (mut met, mut found) = (self.tied.meet(), Vec::new());
        for t in terms {
            let whole = eval.whole(t)?;
            if let Some(alike) = met.alike(t, store.sort(t), whole)
                && eval.value(alike.0)? != eval.value(alike.1)?
            {
                found.push(alike);
            }
        }
        let tied = found.into_iter().map(|alike| self.tied.tie(alike));
        Ok(tied.map(|Alike(a, b)| Axiom::Extensional(a, b)).collect())
    }

    /// Pairs of data terms previously tied by [`Axiom::Extensional`].
    pub(crate) fn extensional_pairs(&self) -> impl Iterator<Item = Alike> + '_ {
        self.tied.pairs()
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
        let mut eval = Eval::new(store, model);
        for Alike(a, b) in self.tied.pairs() {
            if !reads.term(a) || !reads.term(b) {
                continue;
            }
            let va = eval.value(a)?;
            let vb = eval.value(b)?;
            if va != vb && eval.alike(store.sort(a), &va, &vb) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Returns the integer rank function for `sort`, declaring it lazily on first use.
    fn rank<K: Clone + Eq + Hash>(&mut self, store: &mut Store<K>, sort: Sort) -> FnSym {
        *self.ranks.entry(sort).or_insert_with(|| {
            let family = store.family();
            store.function_at(family, &[sort], Sort::INT)
        })
    }
}

/// Term lookups built once per candidate model for data cycle detection.
struct CycleIndex {
    by_value: HashMap<(Sort, Value), TermId>,
    data_nodes: Vec<(Sort, Value, TermId)>,
    node_index: HashMap<(Sort, Value), usize>,
    getter_args: HashMap<(FnSym, Value), TermId>,
    /// By sequence, the term that names each place read by one.
    seq_places: HashMap<(Sort, Value), HashMap<usize, TermId>>,
}

impl CycleIndex {
    fn build<K: Clone + Eq + Hash>(
        store: &Store<K>,
        held: &Reader<'_, K>,
    ) -> Result<Self, Unanswered> {
        let mut all_terms: Vec<TermId> = held.terms().collect();
        all_terms.sort_unstable();
        let mut by_value: HashMap<(Sort, Value), TermId> = HashMap::new();
        let mut data_nodes: Vec<(Sort, Value, TermId)> = Vec::new();
        let mut node_index: HashMap<(Sort, Value), usize> = HashMap::new();
        let mut getter_args: HashMap<(FnSym, Value), TermId> = HashMap::new();
        let mut seq_places: HashMap<(Sort, Value), HashMap<usize, TermId>> = HashMap::new();

        for t in all_terms {
            let sort = store.sort(t);
            let value = held.held(t)?;
            by_value.entry((sort, value.clone())).or_insert(t);
            if store.data(sort).is_some() {
                let key = (sort, value);
                if let std::collections::hash_map::Entry::Vacant(slot) =
                    node_index.entry(key.clone())
                {
                    let idx = data_nodes.len();
                    slot.insert(idx);
                    data_nodes.push((key.0, key.1, t));
                }
            }
            if let Some(app) = store.app(t)
                && let Symbol::Fn(f) = app.head()
                && let &[arg] = app.args()
                && store.reads_data(f)
            {
                let arg_val = held.held(arg)?;
                getter_args.entry((f, arg_val)).or_insert(arg);
            }
            if let Some((SeqOp::At, &[seq, place])) = store.seq_app(t)
                && store.constant(place).is_none()
                && let Some(idx) = held
                    .held(place)?
                    .as_int()
                    .and_then(|n| usize::try_from(n).ok())
            {
                let seq_val = held.held(seq)?;
                let places = seq_places.entry((store.sort(seq), seq_val)).or_default();
                places.entry(idx).or_insert(place);
            }
        }
        Ok(Self {
            by_value,
            data_nodes,
            node_index,
            getter_args,
            seq_places,
        })
    }

    fn edges_for<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        model: &Valuation,
        sort: Sort,
        value: &Value,
        rep: TermId,
    ) -> Vec<(usize, CycleEdge)> {
        let Some(data) = store.data(sort) else {
            return Vec::new();
        };
        let row = |f: FnSym| model.applied(store, f, std::slice::from_ref(value));
        let Some((variant, fields)) = data.reading(row).variant else {
            return Vec::new();
        };
        let mut edges = Vec::new();
        for (getter, field_val) in fields {
            let parent = self
                .getter_args
                .get(&(getter, value.clone()))
                .copied()
                .unwrap_or(rep);
            let field_sort = store.function(getter).result;
            self.collect_field_edges(
                store,
                (parent, variant, getter),
                (field_sort, &field_val),
                &mut edges,
            );
        }
        edges
    }

    fn collect_field_edges<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        (parent, variant, getter): (TermId, usize, FnSym),
        (field_sort, field_val): (Sort, &Value),
        edges: &mut Vec<(usize, CycleEdge)>,
    ) {
        if store.data(field_sort).is_some() {
            if let Some(&target) = self.node_index.get(&(field_sort, field_val.clone())) {
                edges.push((
                    target,
                    CycleEdge {
                        parent,
                        variant,
                        getter,
                        step: CycleStep::Direct,
                        child_sort: field_sort,
                    },
                ));
            }
            return;
        }
        match (field_sort.0, field_val) {
            (SortForm::Seq(seq_sort), Value::Seq(items)) => {
                let elem_sort = store.element_of(seq_sort);
                if store.data(elem_sort).is_none() {
                    return;
                }
                let places = self.seq_places.get(&(field_sort, field_val.clone()));
                for (i, item) in items.iter().enumerate() {
                    let Some(&target) = self.node_index.get(&(elem_sort, item.clone())) else {
                        continue;
                    };
                    let place = places.and_then(|places| places.get(&i)).map_or_else(
                        || Holder::Int(i128::try_from(i).unwrap_or(i128::MAX)),
                        |&place| Holder::Term(place),
                    );
                    edges.push((
                        target,
                        CycleEdge {
                            parent,
                            variant,
                            getter,
                            step: CycleStep::SeqAt(place),
                            child_sort: elem_sort,
                        },
                    ));
                }
            }
            (SortForm::Set(set_sort), Value::Set(members)) => {
                let elem_sort = store.member_of(set_sort);
                if store.data(elem_sort).is_none() {
                    return;
                }
                for item in members {
                    let key = (elem_sort, item.clone());
                    if let (Some(&target), Some(&member)) =
                        (self.node_index.get(&key), self.by_value.get(&key))
                    {
                        edges.push((
                            target,
                            CycleEdge {
                                parent,
                                variant,
                                getter,
                                step: CycleStep::SetMember(member),
                                child_sort: elem_sort,
                            },
                        ));
                    }
                }
            }
            (SortForm::Map(map_sort), Value::Map(pairs)) => {
                self.collect_map_edges(store, (parent, variant, getter), map_sort, pairs, edges);
            }
            _ => {}
        }
    }

    fn collect_map_edges<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        (parent, variant, getter): (TermId, usize, FnSym),
        map_sort: crate::store::sort::held::MapSort,
        pairs: &std::collections::BTreeMap<Value, Value>,
        edges: &mut Vec<(usize, CycleEdge)>,
    ) {
        let (key_sort, val_sort) = store.entries_of(map_sort);
        for (k, v) in pairs {
            if store.data(key_sort).is_some() {
                let key = (key_sort, k.clone());
                if let (Some(&target), Some(&k_term)) =
                    (self.node_index.get(&key), self.by_value.get(&key))
                {
                    edges.push((
                        target,
                        CycleEdge {
                            parent,
                            variant,
                            getter,
                            step: CycleStep::MapKey(k_term),
                            child_sort: key_sort,
                        },
                    ));
                }
            }
            if store.data(val_sort).is_some()
                && let Some(&target) = self.node_index.get(&(val_sort, v.clone()))
                && let Some(&k_term) = self.by_value.get(&(key_sort, k.clone()))
            {
                edges.push((
                    target,
                    CycleEdge {
                        parent,
                        variant,
                        getter,
                        step: CycleStep::MapValue(k_term),
                        child_sort: val_sort,
                    },
                ));
            }
        }
    }
}

/// Finds all edges participating in cycles among data values in `model`.
fn cyclic_edges<K: Clone + Eq + Hash>(
    store: &Store<K>,
    held: &Reader<'_, K>,
    model: &Valuation,
) -> Result<Vec<CycleEdge>, Unanswered> {
    let index = CycleIndex::build(store, held)?;
    let n = index.data_nodes.len();
    if n == 0 {
        return Ok(Vec::new());
    }
    let adj: Vec<Vec<(usize, CycleEdge)>> = index
        .data_nodes
        .iter()
        .map(|(sort, val, rep)| index.edges_for(store, model, *sort, val, *rep))
        .collect();

    // 0 = unvisited, 1 = on DFS stack, 2 = finished
    let mut state = vec![0u8; n];
    let mut stack: Vec<(usize, Option<CycleEdge>)> = Vec::new();
    let mut pos: Vec<Option<usize>> = vec![None; n];
    let mut out = Vec::new();
    let mut seen: HashSet<CycleEdge> = HashSet::new();

    for start in 0..n {
        if state[start] != 0 {
            continue;
        }
        // Iterative DFS frame: (node, next edge index).
        let mut frames: Vec<(usize, usize)> = vec![(start, 0)];
        state[start] = 1;
        pos[start] = Some(stack.len());
        stack.push((start, None));
        while let Some((u, next_edge)) = frames.last_mut() {
            let u = *u;
            let idx = *next_edge;
            if idx >= adj[u].len() {
                state[u] = 2;
                pos[u] = None;
                stack.pop();
                frames.pop();
                continue;
            }
            *next_edge += 1;
            let (v, ref edge) = adj[u][idx];
            if state[v] == 1 {
                if let Some(start_pos) = pos[v] {
                    for (_, on_cycle) in &stack[start_pos + 1..] {
                        if let Some(e) = on_cycle
                            && seen.insert(e.clone())
                        {
                            out.push(e.clone());
                        }
                    }
                    if seen.insert(edge.clone()) {
                        out.push(edge.clone());
                    }
                }
            } else if state[v] == 0 {
                state[v] = 1;
                pos[v] = Some(stack.len());
                stack.push((v, Some(edge.clone())));
                frames.push((v, 0));
            }
        }
    }
    Ok(out)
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
        let fields = self.variant.into_iter().flat_map(|(_, fields)| fields);
        self.tag.into_iter().chain(fields)
    }
}

impl Data {
    /// What a value reads as, by `row`, the value a function gives at it.
    pub(crate) fn reading(&self, mut row: impl FnMut(FnSym) -> Value) -> DataReading {
        let tag = self.tag().map(|f| (f, row(f)));
        let place = self.place(tag.as_ref().map(|(_, value)| value));
        let variant = place.map(|place| {
            (
                place,
                (self.variants()[place].iter())
                    .map(|f| (*f, row(*f)))
                    .collect(),
            )
        });
        DataReading { tag, variant }
    }
}

/// A value made of fields reads them.
impl Enters for DataTheory {
    fn leaf<K: Clone + Eq + Hash>(&mut self, _: &Store<K>, _: TermId) {}

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        let Some(app) = store.app(t) else {
            return;
        };
        match app.head() {
            Symbol::Make(head) => {
                let fields: Box<[TermId]> = app.args().into();
                let idx = self.made.len();
                self.made.push(MadeTerm {
                    made: t,
                    head,
                    fields: fields.clone(),
                });
                self.made_by_sort.entry(head.sort).or_default().push(idx);
                if fields.len() <= EAGER_MADE_FIELDS {
                    for pos in 0..fields.len() {
                        self.tied_fields.insert((t, pos));
                    }
                    self.unstated.push(Axiom::Made {
                        made: t,
                        head,
                        fields,
                    });
                } else {
                    self.unstated.push(Axiom::Made {
                        made: t,
                        head,
                        fields: Box::new([]),
                    });
                    if let Some(data) = store.data(Sort::from(head.sort))
                        && let Some(getters) = data.variants().get(head.place)
                    {
                        for (pos, (&getter, &field)) in
                            getters.iter().zip(fields.iter()).enumerate()
                        {
                            if self.getters_seen.contains(&getter)
                                && self.tied_fields.insert((t, pos))
                            {
                                self.unstated.push(Axiom::MadeField {
                                    made: t,
                                    getter,
                                    field,
                                });
                            }
                        }
                    }
                }
            }
            Symbol::Fn(getter) => {
                let &[arg] = app.args() else {
                    return;
                };
                let SortForm::Any(sort) = store.sort(arg).0 else {
                    return;
                };
                let Some(data) = store.data(Sort::from(sort)) else {
                    return;
                };
                if !store.reads_data(getter) || !self.getters_seen.insert(getter) {
                    return;
                }
                let Some(indices) = self.made_by_sort.get(&sort) else {
                    return;
                };
                for &idx in indices {
                    let item = &self.made[idx];
                    if let Some(getters) = data.variants().get(item.head.place) {
                        for (pos, (&g, &field)) in
                            getters.iter().zip(item.fields.iter()).enumerate()
                        {
                            if g == getter && self.tied_fields.insert((item.made, pos)) {
                                self.unstated.push(Axiom::MadeField {
                                    made: item.made,
                                    getter,
                                    field,
                                });
                            }
                        }
                    }
                }
            }
            Symbol::Member
            | Symbol::Size
            | Symbol::Set(_)
            | Symbol::Seq(_)
            | Symbol::Map(_)
            | Symbol::Decimal(_) => {}
        }
    }

    fn axioms<K: Clone + Eq + Hash>(&mut self, _: &mut Store<K>) -> Checked<Vec<Axiom>> {
        Ok(std::mem::take(&mut self.unstated))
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
        let reads = held.reads();
        let mut terms: Vec<(TermId, &Data)> = (held.terms())
            .filter(|&t| reads.term(t))
            .filter_map(|t| Some((t, store.data(store.sort(t))?)))
            .collect();
        terms.sort_unstable_by_key(|(t, _)| *t);
        let (mut met, mut out) = (self.tied.meet(), Vec::new());
        for (t, data) in terms {
            let value = held.held(t)?;
            let row = |f: FnSym| model.applied(store, f, std::slice::from_ref(&value));
            let reading: Vec<Value> = data.reading(row).each().map(|(_, one)| one).collect();
            if let Some(alike) = met.alike(t, store.sort(t), reading)
                && held.held(alike.0)? != value
            {
                out.push(DataDiffers::Alike(alike));
            }
        }
        out.extend(
            cyclic_edges(store, held, model)?
                .into_iter()
                .map(DataDiffers::Cycle),
        );
        Ok(out)
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        differs: DataDiffers,
    ) -> Result<Vec<Axiom>, Unanswered> {
        match differs {
            DataDiffers::Alike(alike) => {
                let Alike(a, b) = self.tied.tie(alike);
                Ok(vec![Axiom::Extensional(a, b)])
            }
            DataDiffers::Cycle(edge) => {
                if !self.ranked.insert(edge.clone()) {
                    return Ok(Vec::new());
                }
                let step = match edge.step {
                    CycleStep::Direct => SubtermStep::Direct,
                    CycleStep::SeqAt(place) => SubtermStep::SeqAt(place.term(store)?),
                    CycleStep::SetMember(member) => SubtermStep::SetMember(member),
                    CycleStep::MapKey(key) => SubtermStep::MapKey(key),
                    CycleStep::MapValue(key) => SubtermStep::MapValue(key),
                };
                let rank_parent = self.rank(store, store.sort(edge.parent));
                let rank_child = self.rank(store, edge.child_sort);
                Ok(vec![Axiom::DataRank(DataRank {
                    parent: edge.parent,
                    variant: edge.variant,
                    getter: edge.getter,
                    step,
                    rank_parent,
                    rank_child,
                })])
            }
        }
    }
}
