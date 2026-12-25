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
        todo!()
    }
}

impl Owns<Id<u32>> for DiagLayer {
    fn holds(&self, id: Id<u32>) -> bool {
        todo!()
    }
}

#[derive(Debug)]
struct RootTable {
    entries: Layered<DiagLayer>,
}

impl Ground<RootTable> for RootTable {
    fn ground(&self) -> &RootTable {
        todo!()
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
        todo!()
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
        todo!()
    }

    fn twice(&self, later: Self, _at: Span) -> Self {
        todo!()
    }
}

#[test]
fn layered_excludes_shared_ground_diags_and_resolves_holding_layer() {
    todo!()
}

#[derive(Clone, Default)]
struct Empty;
impl NoIds for Empty {}

#[derive(Clone, Debug, Diagnosed)]
struct DiagFact(Option<Diag>);

impl Settles for DiagFact {
    fn twice(&self, later: Self, _at: Span) -> Self {
        todo!()
    }
}

#[test]
fn settled_table_start_on_ground_and_conflict_rules() {
    todo!()
}
