//! Integration tests for `fair-core-ids` layered tables, diagnostic folding, and `Settled`.

use std::sync::Arc;

use fair_base::{Codes, Name, Parts as _};
use fair_core_ids::{
    Ground, LayerEntries, Layered, Mints, NoIds, Owns, Settled, Settles, StageId, TableBase,
};
use fair_lang_base::{Arena, Carried, Diag, Diagnosed, Diags, FileId, Id, Message, Span, Table};
use fair_syntax::{NodeId, NodeRef, Slot};

#[derive(Clone, Copy, Debug, Codes)]
#[codes(word = "core")]
enum CoreCode {
    /// Std ground diag.
    #[codes(code = "std", severity = Error)]
    Std,
    /// Design layer 1 diag.
    #[codes(code = "l1", severity = Error)]
    L1,
    /// Design layer 2 diag.
    #[codes(code = "l2", severity = Warning)]
    L2,
}

#[derive(Clone, Debug, Default, Diagnosed)]
struct DiagLayer {
    arena: Arena<u32>,
    diags: Vec<Diag>,
}

impl LayerEntries for DiagLayer {
    fn after(below: &Self) -> Self {
        DiagLayer {
            arena: Arena::after(below.arena.next()),
            diags: Vec::new(),
        }
    }
}

impl Owns<Id<u32>> for DiagLayer {
    fn holds(&self, id: Id<u32>) -> bool {
        self.arena.holds(id)
    }
}

#[derive(Debug)]
struct RootTable {
    entries: Layered<DiagLayer>,
}

impl Ground<RootTable> for RootTable {
    fn ground(&self) -> &RootTable {
        self
    }
}

#[derive(Clone, Copy)]
struct Gate;

struct Minter;
impl Mints<u32> for Minter {
    type Mint = Gate;
}

struct CarriedEntry;
impl Table for CarriedEntry {
    type Ids = Carried;
}
impl Mints<CarriedEntry> for Minter {
    type Mint = Gate;
}

#[derive(Default)]
struct BorrowedLayer<'a>(Option<&'a u32>);
impl NoIds for BorrowedLayer<'_> {}
impl Owns<u32> for BorrowedLayer<'_> {
    fn holds(&self, id: u32) -> bool {
        self.0 == Some(&id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum OpenFact {
    Open(u32),
    Closed(u32),
    Twice(u32, u32),
}

impl Settles for OpenFact {
    fn open(&self) -> bool {
        matches!(self, OpenFact::Open(_))
    }

    fn twice(&self, later: Self, _at: Span) -> Self {
        let a = match *self {
            OpenFact::Open(v) | OpenFact::Closed(v) | OpenFact::Twice(v, _) => v,
        };
        let b = match later {
            OpenFact::Open(v) | OpenFact::Closed(v) | OpenFact::Twice(v, _) => v,
        };
        OpenFact::Twice(a, b)
    }
}

#[test]
fn layered_excludes_shared_ground_diags_and_resolves_holding_layer() {
    let std_span = Span::point(FileId::of_std(0), 1);
    let design_span = Span::point(FileId::of_design(0), 2);

    let mut std_l1 = Layered::<DiagLayer>::default();
    let std_l1_id = std_l1.own_mut().arena.alloc(10);
    std_l1.own_mut().diags.push(Diag::new(
        CoreCode::Std,
        std_span,
        Message::from("std layer 1 diag"),
    ));
    let mut std_l2 = std_l1.on();
    let std_l2_id = std_l2.own_mut().arena.alloc(15);
    std_l2.own_mut().diags.push(Diag::new(
        CoreCode::Std,
        std_span,
        Message::from("std layer 2 diag"),
    ));

    let shared = Arc::new(RootTable { entries: std_l2 });
    let base = TableBase::of(shared);
    let mut design_l1 = Layered::start(&base, |root| &root.entries, |x| x);
    let d1_id = design_l1.own_mut().arena.alloc(20);
    design_l1.own_mut().diags.push(Diag::new(
        CoreCode::L1,
        design_span,
        Message::from("layer 1"),
    ));

    let mut design_l2 = design_l1.on();
    let d2_id = design_l2.own_mut().arena.alloc(30);
    design_l2.own_mut().diags.push(Diag::new(
        CoreCode::L2,
        design_span,
        Message::from("layer 2"),
    ));

    // Shared std ground diagnostics (all layers) are excluded; kept design layers + own layer are included.
    let codes: Vec<String> = Diags::of(&design_l2)
        .into_iter()
        .map(|d| d.code().to_string())
        .collect();
    assert_eq!(codes, vec!["core.l1", "core.l2"]);

    // `holding` walks own, kept, and every layer of the shared ground chain.
    assert_eq!(*design_l2.holding(std_l1_id).arena.get(std_l1_id), 10);
    assert_eq!(*design_l2.holding(std_l2_id).arena.get(std_l2_id), 15);
    assert_eq!(*design_l2.holding(d1_id).arena.get(d1_id), 20);
    assert_eq!(*design_l2.holding(d2_id).arena.get(d2_id), 30);

    // StageId minting, arena_ids iteration, and default StagePart impl on Carried tables.
    let mut arena = Arena::<u32>::new();
    let stage_id = StageId::<Minter, u32>::mint(Gate, &mut arena, 99);
    assert_eq!(*arena.get(stage_id.id(Gate)), 99);
    let minted: Vec<_> = StageId::<Minter, u32>::arena_ids(Gate, &arena).collect();
    assert_eq!(minted, vec![stage_id]);

    let mut carried_arena = Arena::<CarriedEntry>::new();
    let carried_id = StageId::<Minter, CarriedEntry>::mint(Gate, &mut carried_arena, CarriedEntry);
    let mut walked = Vec::new();
    carried_id.parts(&mut |id: StageId<Minter, CarriedEntry>| walked.push(id));
    assert_eq!(walked, vec![carried_id]);

    // Non-'static Layered<T> supports on(), layers(), kept(), and holding().
    let local_a = 1_u32;
    let local_b = 2_u32;
    let mut b1 = Layered::<BorrowedLayer<'_>>::default();
    b1.own_mut().0 = Some(&local_a);
    let mut b2 = b1.on();
    b2.own_mut().0 = Some(&local_b);
    assert_eq!(b2.layers().count(), 2);
    assert_eq!(b2.kept().count(), 2);
    assert_eq!(b2.holding(local_a).0, Some(&local_a));
    assert_eq!(b2.holding(local_b).0, Some(&local_b));
}

#[derive(Clone, Default)]
struct Empty;
impl NoIds for Empty {}

#[derive(Clone, Debug, Diagnosed)]
struct DiagFact(Option<Diag>);

impl Settles for DiagFact {
    fn twice(&self, later: Self, _at: Span) -> Self {
        later
    }
}

#[test]
fn settled_table_start_on_ground_and_conflict_rules() {
    let mut nodes: Arena<Name> = Arena::new();
    let n0: NodeRef = NodeId {
        file: FileId::of_design(0),
        slot: Slot::from(nodes.alloc(fair_base::fixed!(Name, "item"))),
    };
    let span = Span::point(FileId::of_design(0), 0);

    let ground = TableBase::<Settled<OpenFact>>::ground();
    let mut t1 = Settled::start(&ground, |s| s);
    t1.settle(n0, OpenFact::Open(1), span);
    assert_eq!(t1.get(n0), Some(&OpenFact::Open(1)));

    // Higher layer settles an open lower fact cleanly.
    let mut t2 = t1.on();
    t2.settle(n0, OpenFact::Closed(2), span);
    assert_eq!(t2.get(n0), Some(&OpenFact::Closed(2)));

    // Second settle in same layer invokes `twice`.
    t2.settle(n0, OpenFact::Closed(3), span);
    assert_eq!(t2.get(n0), Some(&OpenFact::Twice(2, 3)));

    // Higher layer over closed lower fact invokes `twice`.
    let mut t3 = t2.on();
    t3.settle(n0, OpenFact::Open(4), span);
    assert_eq!(t3.get(n0), Some(&OpenFact::Twice(2, 4)));

    let _ = Layered::<Empty>::default().on();

    // Settled forwards diagnostics from kept layers' values while excluding shared std ground.
    let std_span = Span::point(FileId::of_std(0), 1);
    let n1: NodeRef = NodeId {
        file: FileId::of_design(0),
        slot: Slot::from(nodes.alloc(fair_base::fixed!(Name, "other"))),
    };
    let mut std_settled = Settled::<DiagFact>::default();
    std_settled.settle(
        n0,
        DiagFact(Some(Diag::new(
            CoreCode::Std,
            std_span,
            Message::from("std settled diag"),
        ))),
        std_span,
    );
    let settled_base = TableBase::of(Arc::new(std_settled));
    let mut s1 = Settled::start(&settled_base, |s| s);
    s1.settle(
        n1,
        DiagFact(Some(Diag::new(
            CoreCode::L1,
            span,
            Message::from("settled l1 diag"),
        ))),
        span,
    );
    let mut s2 = s1.on();
    s2.settle(
        n0,
        DiagFact(Some(Diag::new(
            CoreCode::L2,
            span,
            Message::from("settled l2 diag"),
        ))),
        span,
    );
    let settled_codes: Vec<String> = Diags::of(&s2)
        .into_iter()
        .map(|d| d.code().to_string())
        .collect();
    assert_eq!(settled_codes, vec!["core.l1", "core.l2"]);

    // `Settled::iter` iterates only keys of the first kept layer (`s1`: `n1`), excluding shared `std_settled` and later-only keys.
    let iterated: Vec<NodeRef> = s2.iter().map(|(node, _)| node).collect();
    assert_eq!(iterated, vec![n1]);
}
