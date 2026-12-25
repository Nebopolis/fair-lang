//! The `interim` a hole chosen among a set owes, read from the syntax tree.

use crate::codes::OpenCode;
use fair_base::DeclaredCode;
use fair_interp::eval::Eval;
use fair_sema::model::declared::kind;
use fair_syntax::{File, Spot};

use crate::check::Report;
use crate::finding::Found;
use crate::layer::Cx;
use crate::within::Subject;

/// What a node owes on a hole.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Owes {
    /// A hole chosen among a set with no `interim`.
    Interim,
    /// A hole whose `interim` is none of the values it may take.
    Outside,
}

impl Found for Owes {
    fn code(&self) -> &'static DeclaredCode {
        match self {
            Owes::Interim | Owes::Outside => OpenCode::Interim,
        }
        .declared()
    }
}

fair_base::words!(Owes: fair_deliver::FindingCites {
    Owes::Interim => ["a hole chosen among a set names the `interim` the code implements"],
    Owes::Outside => ["the `interim` of this hole is none of the values the hole may take"],
});

/// The check of the `interim` each hole owes: one where the hole is chosen
/// among a set, and one the hole may take. The second is asked of the holes
/// of a const and of a field's default.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let mut eval = Eval::over(cx.within());
    let consts = cx.declared_by_design::<kind::Const>();
    let consts = consts.filter_map(|one| Some(one.sound()?.root()));
    let defaults = cx.declared_by_design::<kind::Field>();
    let defaults = defaults.filter_map(|one| Some(one.sound()?.root()));
    for root in consts.chain(defaults) {
        for at in eval.interims_outside(root) {
            out.say((at, Subject::WHOLE), &Owes::Outside);
        }
    }
    for (_, source) in cx.parsed().sources() {
        let tree = source.file();
        let tops = tree.tops().into_iter().map(|(spot, _)| spot);
        let mut spots: Vec<Spot> = tops.collect();
        while let Some(spot) = spots.pop() {
            let Some(node) = tree.node_of(spot) else {
                continue;
            };
            spots.extend(tree.outline(spot).under().iter().map(|(under, _)| *under));
            for owes in owed(tree, spot) {
                out.say((node, Subject::WHOLE), &owes);
            }
        }
    }
}

/// What the node at `spot` of `file` owes.
fn owed(file: &File, spot: Spot) -> Vec<Owes> {
    let mut owes = Vec::new();
    if let Some(hole) = file.hole(spot)
        && hole.owes_interim()
    {
        owes.push(Owes::Interim);
    }
    owes
}
