//! Std's own text, checked once as a layer of its own over the shipped
//! library and the language's test kinds of deliverable: a design's check asks
//! nothing of it.

use crate::finding::{Findings, OpenItems};
use crate::items::CheckRoles;

#[test]
fn every_goal_about_std_s_own_text_holds() {
    let interpreted = fair_deliver::fixture::std().interpreted();
    let roles = CheckRoles::find(interpreted.model()).expect("std holds what the checks read");
    let (_, _, ledger, _) = crate::run::over(interpreted, roles, None, Findings::default());
    let mut ledger_findings = Findings::default();
    ledger.render(&mut ledger_findings, &mut OpenItems::default());
    let failing: Vec<String> = (ledger_findings.iter())
        .map(|(key, _)| format!("{:?} {}", key.at, key.code))
        .collect();
    assert!(!ledger.rows().is_empty(), "std's text asks goals");
    assert_eq!(failing, Vec::<String>::new());
}
