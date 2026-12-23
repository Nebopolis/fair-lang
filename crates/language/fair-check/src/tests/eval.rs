//! What the checks find where an obligation breaks or a line does not read.

use fair_base::DeclaredCode;
use fair_syntax::ParseCode;
use fair_types::codes::TypesCode;

use super::Design;

#[test]
fn a_broken_obligation_is_one_refinement_error_at_its_value() {
    let text = "type pos = int where self > 0\nconst zero: pos = 0\n";
    let design = Design::load(text);
    let checked = design.checked();
    let found: Vec<_> = checked.findings().collect();
    let [finding] = found.as_slice() else {
        panic!("one finding: {found:?}");
    };
    assert_eq!(finding.code(), TypesCode::Refinement.declared());
    assert!(finding.severity().is_error());
    let source = format!("# fair\n{text}");
    let value = u32::try_from(source.rfind('0').expect("the value")).expect("a small file");
    assert_eq!(finding.span().start(), value);
}

#[test]
fn a_line_no_form_reads_is_a_finding() {
    let design = Design::load("const k: int = 1 +\n");
    let checked = design.checked();
    let codes: Vec<&'static DeclaredCode> = checked.findings().map(|shown| shown.code()).collect();
    assert!(codes.contains(&ParseCode::Syntax.declared()), "{codes:?}");
}
