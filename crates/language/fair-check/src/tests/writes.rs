//! The words of the places a call writes: each field read of a root is named.

use super::Design;
use fair_base::Plainly;
use fair_types::codes::TypesCode;

#[test]
fn two_places_that_end_in_one_field_are_both_named() {
    let text = "record leaf { n: int }\nrecord pair { from: leaf, to: leaf }\n\
        effect inner(p: pair) writes p.from.n, p.to.n\n\
        effect short(p: pair) do inner(p)\n";
    let design = Design::load(text);
    let checked = design.checked();
    let said: Vec<String> = (checked.findings())
        .filter(|shown| shown.code() == TypesCode::Writes.declared())
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect();
    let all = said.join("\n");
    assert!(
        all.contains("`a.leaf.n` of `a.pair.from` of `a.short.p`"),
        "{all}"
    );
    assert!(
        all.contains("`a.leaf.n` of `a.pair.to` of `a.short.p`"),
        "{all}"
    );
}
