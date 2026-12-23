//! The ids a container mints and the facts a table settles, over a test
//! container.

use std::sync::Arc;

use fair_base::Name;
use fair_lang_base::{Arena, FileId, Span};
use fair_syntax::{NodeId, NodeRef, Slot};

use crate::{LayerEntries, Layered, Mints, Settled, Settles, StageId, TableBase};

#[derive(Clone, Copy)]
struct Gate;

/// One layer of the test container: the words it minted.
#[derive(Clone, Debug, Default)]
struct Words {
    list: Arena<&'static str>,
}

impl LayerEntries for Words {
    fn after(below: &Words) -> Words {
        Words {
            list: Arena::after(below.list.next()),
        }
    }
}

/// A container of words in layers, which mints their ids.
#[derive(Clone, Debug, Default)]
struct Vocabulary(Layered<Words>);

impl Vocabulary {
    fn on(self) -> Self {
        Vocabulary(self.0.on())
    }
}

impl Mints<&'static str> for Vocabulary {
    type Mint = Gate;
}

type Word = StageId<Vocabulary, &'static str>;

impl Vocabulary {
    fn mint(&mut self, word: &'static str) -> Word {
        StageId::mint(Gate, &mut self.0.own_mut().list, word)
    }

    fn minted(&self, depth: usize) -> impl Iterator<Item = Word> + use<> {
        let ids = self
            .0
            .layers()
            .nth(depth)
            .map(|layer| StageId::arena_ids(Gate, &layer.list));
        ids.into_iter().flatten()
    }
}

#[test]
fn a_minted_id_reads_its_entry_in_the_container_that_minted_it() {
    let mut words = Vocabulary::default();
    let first = words.mint("first");
    let second = words.mint("second");
    let list = &words.0.own().list;
    assert_eq!(list.get(first.id(Gate)), &"first");
    assert_eq!(list.get(second.id(Gate)), &"second");
    assert_ne!(first, second);
    assert!(first < second);
    assert_eq!(second.id(Gate).index(), 1);
}

#[test]
fn the_ids_of_a_layer_are_listed_by_depth_across_a_continued_layer() {
    let mut words = Vocabulary::default();
    let below: Vec<Word> = vec![words.mint("a"), words.mint("b")];
    let mut words = words.on();
    let above: Vec<Word> = vec![words.mint("c")];
    assert_eq!(words.minted(0).collect::<Vec<_>>(), above);
    assert_eq!(words.minted(1).collect::<Vec<_>>(), below);
    assert_eq!(words.minted(2).count(), 0);
    assert_eq!(above[0].id(Gate).index(), 2);
}

/// A fact of the test table: closed once settled, or open to one answer in
/// a layer above.
#[derive(Clone, Debug, PartialEq)]
enum Fact {
    Closed(u8),
    Open(u8),
    Twice,
}

impl Settles for Fact {
    fn open(&self) -> bool {
        matches!(self, Fact::Open(_))
    }

    fn twice(&self, _later: Fact, _at: Span) -> Fact {
        Fact::Twice
    }
}

/// `count` nodes, each at a place of its own.
fn nodes<const N: usize>() -> [NodeRef; N] {
    let mut arena = Arena::<Name>::new();
    std::array::from_fn(|_| NodeId {
        file: FileId::of_design(0),
        slot: Slot::from(arena.alloc("x".parse().expect("a name"))),
    })
}

/// Settles `fact` at `node`, as a second settle gives `Fact::Twice`.
fn settle(table: &mut Settled<Fact>, node: NodeRef, fact: Fact) {
    table.settle(node, fact, Span::point(FileId::of_design(0), 0));
}

#[test]
fn a_node_no_layer_holds_takes_its_fact() {
    let [node, other] = nodes();
    let mut table = Settled::default();
    settle(&mut table, node, Fact::Closed(1));
    assert_eq!(table.get(node), Some(&Fact::Closed(1)));
    assert_eq!(table.get(other), None);
}

#[test]
fn a_node_the_own_layer_holds_stores_the_second_settle() {
    let [node] = nodes();
    let mut table = Settled::default();
    settle(&mut table, node, Fact::Open(1));
    settle(&mut table, node, Fact::Closed(2));
    assert_eq!(table.get(node), Some(&Fact::Twice));
}

#[test]
fn a_closed_fact_below_makes_the_settle_a_second_one() {
    let [node] = nodes();
    let mut below = Settled::default();
    settle(&mut below, node, Fact::Closed(1));
    let mut table = below.on();
    settle(&mut table, node, Fact::Closed(2));
    assert_eq!(table.get(node), Some(&Fact::Twice));
}

#[test]
fn an_open_fact_below_takes_the_answer_once() {
    let [node, still_open] = nodes();
    let mut below = Settled::default();
    settle(&mut below, node, Fact::Open(1));
    settle(&mut below, still_open, Fact::Open(1));
    let mut table = below.on();
    settle(&mut table, node, Fact::Closed(2));
    assert_eq!(table.get(node), Some(&Fact::Closed(2)));
    settle(&mut table, node, Fact::Closed(3));
    assert_eq!(table.get(node), Some(&Fact::Twice));
    // Even an open fact written in the own layer cannot be settled a second time in that layer.
    settle(&mut table, still_open, Fact::Open(2));
    assert_eq!(table.get(still_open), Some(&Fact::Open(2)));
    settle(&mut table, still_open, Fact::Closed(3));
    assert_eq!(table.get(still_open), Some(&Fact::Twice));
}

/// What the table over it stands on.
struct Root {
    facts: Settled<Fact>,
}

#[test]
fn a_read_layer_answers_a_get_but_is_no_part_of_an_iter() {
    let [read, first, kept] = nodes();
    let mut root = Root {
        facts: Settled::default(),
    };
    settle(&mut root.facts, read, Fact::Closed(1));
    let base = TableBase::of(Arc::new(root));
    let mut table = Settled::<Fact>::start(&base, |root: &Root| &root.facts);
    settle(&mut table, first, Fact::Open(2));
    let mut table = table.on();
    settle(&mut table, first, Fact::Closed(3));
    settle(&mut table, kept, Fact::Closed(4));
    assert_eq!(table.get(read), Some(&Fact::Closed(1)));
    assert_eq!(table.get(kept), Some(&Fact::Closed(4)));
    // The first kept layer holds only `first`, whose nearest fact is the answer.
    let listed: Vec<_> = table.iter().collect();
    assert_eq!(listed, [(first, &Fact::Closed(3))]);
}
