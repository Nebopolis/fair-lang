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
        todo!()
    }
}

/// A container of words in layers, which mints their ids.
#[derive(Clone, Debug, Default)]
struct Vocabulary(Layered<Words>);

impl Vocabulary {
    fn on(self) -> Self {
        todo!()
    }
}

impl Mints<&'static str> for Vocabulary {
    type Mint = Gate;
}

type Word = StageId<Vocabulary, &'static str>;

impl Vocabulary {
    fn mint(&mut self, word: &'static str) -> Word {
        todo!()
    }

    fn minted(&self, depth: usize) -> impl Iterator<Item = Word> + use<> {
        todo!()
    }
}

#[test]
fn a_minted_id_reads_its_entry_in_the_container_that_minted_it() {
    todo!()
}

#[test]
fn the_ids_of_a_layer_are_listed_by_depth_across_a_continued_layer() {
    todo!()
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
        todo!()
    }

    fn twice(&self, _later: Fact, _at: Span) -> Fact {
        todo!()
    }
}

/// `count` nodes, each at a place of its own.
fn nodes<const N: usize>() -> [NodeRef; N] {
    todo!()
}

/// Settles `fact` at `node`, as a second settle gives `Fact::Twice`.
fn settle(table: &mut Settled<Fact>, node: NodeRef, fact: Fact) {
    todo!()
}

#[test]
fn a_node_no_layer_holds_takes_its_fact() {
    todo!()
}

#[test]
fn a_node_the_own_layer_holds_stores_the_second_settle() {
    todo!()
}

#[test]
fn a_closed_fact_below_makes_the_settle_a_second_one() {
    todo!()
}

#[test]
fn an_open_fact_below_takes_the_answer_once() {
    todo!()
}

/// What the table over it stands on.
struct Root {
    facts: Settled<Fact>,
}

#[test]
fn a_read_layer_answers_a_get_but_is_no_part_of_an_iter() {
    todo!()
}
