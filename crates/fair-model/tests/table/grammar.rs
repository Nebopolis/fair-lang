//! The table speaks of the whole language: each part of the grammar stands in
//! one of its designs, or `grammar.toml` says why none has it.

use std::collections::{BTreeMap, BTreeSet};

use fair_lang_base::FileId;
use fair_syntax::Language;

use crate::parts::{Parts, file, folder};
use crate::{composed, each, pairs};

#[test]
fn each_part_of_the_grammar_stands_in_a_design_of_the_table() {
    let parts = Parts::read();
    // Each part of the table once, with plain ones beside it.
    let cells = parts.cells().into_iter().filter(|cell| {
        let is_plain = [
            cell.statement.0 == "state",
            cell.step.0 == "transition",
            cell.place.0 == "var",
        ];
        is_plain.into_iter().filter(|is_plain| *is_plain).count() >= 2
    });
    let (designs, _) = composed(&parts, &cells.collect::<Vec<_>>());
    let of_cells = designs.into_iter().map(|(_, design)| design.text);
    let texts: BTreeSet<String> = of_cells.chain(pairs::texts()).collect();
    let texts: Vec<String> = texts.into_iter().collect();
    let lang = Language::new();
    let read = each(&texts, |text| {
        let read = lang.pieces_read(FileId::of_design(0), text);
        let parts = read.into_iter().flatten().flat_map(|piece| piece.parts);
        parts.collect::<BTreeSet<usize>>()
    });
    let stands: BTreeSet<usize> = read.into_iter().flatten().collect();
    // A keyword in a name's place is a name as any other.
    let missing: BTreeSet<String> = (lang.grammar_parts().into_iter().enumerate())
        .filter(|(nth, part)| !stands.contains(nth) && !part.starts_with("KEYWORD: "))
        .map(|(_, part)| part)
        .collect();
    let why: BTreeMap<String, String> = file(&folder().join("grammar.toml"));
    let listed: BTreeSet<String> = why.keys().cloned().collect();
    let new: Vec<_> = missing.difference(&listed).collect();
    let gone: Vec<_> = listed.difference(&missing).collect();
    assert!(
        new.is_empty() && gone.is_empty() && why.values().all(|why| !why.is_empty()),
        "no design of the table has {new:#?}, and some design has {gone:#?}"
    );
}
