//! Which types have a value: the least answer over the declarations, where a
//! type has one if one way to build it has a value for each of its parts. A
//! record or an enum that has none is refused where it is declared.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Cited, CitedText};
use fair_lang_base::{ErrorCode, Reported, Span, error_code};
use fair_names::cycle::{Cycles, Graph};
use fair_names::symbols::{FieldId, Generic, Group as _, TypeParamId};

use super::WayParts;
use crate::SignedFiles;
use crate::codes::TypesCode;
use crate::kind::{Infer, OpenTy, OpenTypes};

/// A record or an enum over its own type parameters, with those of them that
/// stand for a type with no value.
type Asked = (OpenTy, BTreeSet<TypeParamId>);

/// Which types of `signed` have a value, as far as found.
struct Valued<'a> {
    signed: &'a SignedFiles,
    types: OpenTypes,
    /// The records and enums a value is found of.
    found: BTreeSet<Asked>,
    /// Those asked of which none is found.
    left: BTreeSet<Asked>,
}

impl Valued<'_> {
    /// The record or enum `of` over its own type parameters.
    fn whole(&mut self, of: Generic) -> Option<OpenTy> {
        let own = self.own(of);
        match of {
            Generic::Record(of) => Some(self.types.record(of, own)),
            Generic::Enum(of) => Some(self.types.enumerated(of, own)),
            _ => None,
        }
    }

    fn own(&mut self, of: Generic) -> Vec<OpenTy> {
        let params = self.signed.names().symbols().under::<TypeParamId>(of);
        params.iter().map(|one| self.types.param(*one)).collect()
    }

    /// Each way a value of `ty` is built, none where they are not listed: such
    /// a type has a value, or is another error.
    fn ways(&mut self, ty: OpenTy) -> Option<Vec<WayParts<Infer>>> {
        let records = self.signed.records();
        let ways = records.ways(&self.types, ty).ok()?;
        ways.with_parts(records, &mut self.types).ok()
    }

    /// What `ty` asks, where it is a record or an enum, `lacking` being the
    /// type parameters that stand for a type with no value.
    fn asked(&mut self, ty: OpenTy, lacking: &BTreeSet<TypeParamId>) -> Option<Asked> {
        let (of, args) = self.types.ty(ty).declared_at()?;
        let args = args.to_vec();
        let own = self.own(of);
        let whole = self.types.at_args(ty, own);
        let params = self.signed.names().symbols().under::<TypeParamId>(of);
        let none = params.iter().zip(args);
        let none = none.filter(|(_, arg)| !self.is_found(*arg, lacking));
        Some((whole, none.map(|(param, _)| *param).collect()))
    }

    /// Whether a value of `ty` is found yet, where each of `lacking` stands
    /// for a type with none.
    fn is_found(&mut self, ty: OpenTy, lacking: &BTreeSet<TypeParamId>) -> bool {
        let ty = self.types.unrefined(ty);
        if let Some(param) = self.types.ty(ty).as_param() {
            return !lacking.contains(&param);
        }
        let Some(asked) = self.asked(ty, lacking) else {
            return self.is_built(ty, lacking);
        };
        let is_found = self.found.contains(&asked);
        if !is_found {
            self.left.insert(asked);
        }
        is_found
    }

    /// Whether one way to build a value of `ty` has one found for each part.
    fn is_built(&mut self, ty: OpenTy, lacking: &BTreeSet<TypeParamId>) -> bool {
        self.ways(ty).is_none_or(|ways| {
            let mut each = ways.iter();
            each.any(|(_, parts)| parts.iter().all(|(_, part)| self.is_found(*part, lacking)))
        })
    }

    /// Whether `ty` has a value, whatever its type parameters stand for that
    /// has one.
    fn has(&mut self, ty: OpenTy) -> bool {
        let lacking = BTreeSet::new();
        while !self.is_found(ty, &lacking) {
            let before = (self.found.len(), self.left.len());
            for asked in self.left.clone() {
                if self.is_built(asked.0, &asked.1) {
                    self.left.remove(&asked);
                    self.found.insert(asked);
                }
            }
            // A round that finds no value and asks nothing new is the last.
            if before == (self.found.len(), self.left.len()) {
                return false;
            }
        }
        true
    }

    /// Adds to `out` each record and enum with no value that a value of `ty`,
    /// which has none, needs one of first. `through` is the fields on the way
    /// to `ty`, and `seen` what was read on it.
    fn needs(
        &mut self,
        ty: OpenTy,
        through: &mut Vec<FieldId>,
        seen: &mut BTreeSet<Asked>,
        out: &mut Vec<Need>,
    ) {
        for (field, part) in (self.ways(ty).into_iter().flatten()).flat_map(|(_, parts)| parts) {
            let part = self.types.unrefined(part);
            if self.has(part) {
                continue;
            }
            let held = through.len();
            through.extend(field);
            let of = self.types.ty(part).declared_at().map(|(of, _)| of);
            let whole = of.and_then(|of| Some((of, self.whole(of)?)));
            if let Some((of, whole)) = whole
                && !self.has(whole)
            {
                let through = through.clone();
                out.push(Need { of, through });
            } else {
                // A type that grows as it nests asks the same again.
                let asked = self.asked(part, &BTreeSet::new());
                if asked.is_none_or(|asked| seen.insert(asked)) {
                    self.needs(part, through, seen, out);
                }
            }
            through.truncate(held);
        }
    }
}

/// What a value of a record or an enum needs a value of first.
struct Need {
    of: Generic,
    /// The fields on the way to it.
    through: Vec<FieldId>,
}

/// The records and enums that have no value, each with what it needs.
struct Valueless<'a> {
    signed: &'a SignedFiles,
    needs: BTreeMap<Generic, Vec<Need>>,
}

impl Valueless<'_> {
    fn needs(&self, of: Generic) -> impl Iterator<Item = &Need> {
        self.needs.get(&of).into_iter().flatten()
    }
}

impl Graph for Valueless<'_> {
    type Node = Generic;

    fn next(&self, node: Generic) -> impl Iterator<Item = (Generic, Span)> {
        let names = self.signed.names();
        let at = (names.symbols().node(node.symbol())).map(|at| names.files().span(at));
        (self.needs(node)).filter_map(move |need| Some((need.of, at?)))
    }
}

impl Cycles for Valueless<'_> {
    const CODE: ErrorCode = error_code!(TypesCode::Recursion);

    fn says(&self, cycle: &[Generic]) -> CitedText<Cited> {
        let symbols = self.signed.names().symbols();
        let next = cycle.iter().cycle().skip(1);
        let through = cycle.iter().zip(next).flat_map(|(of, next)| {
            let need = self.needs(*of).find(|need| need.of == *next);
            need.into_iter().flat_map(|need| &need.through)
        });
        let mut said = CitedText::new().text("no value of ");
        if let Some(of) = cycle.first() {
            said = said.cite(symbols.path(of.symbol()));
        }
        said = said.text(" can exist, since each needs another one first, through ");
        for (at, field) in through.enumerate() {
            let and = if at > 0 { " → " } else { "" };
            said = said.text(and).cite(symbols.path(*field));
        }
        said.text(": make a field on that way optional, a list, or an enum with a case that stops")
    }
}

/// Each record and enum of the layer's own files on a circle of those that
/// need a value of the next first, so that none has one, with the circle's
/// error.
pub(crate) fn valueless(signed: &SignedFiles) -> BTreeMap<Generic, Reported> {
    let mut valued = Valued {
        signed,
        types: signed.open(),
        found: BTreeSet::new(),
        left: BTreeSet::new(),
    };
    let mut needs = BTreeMap::new();
    for of in (signed.names().decls()).filter_map(|decl| Generic::of(decl.symbol())) {
        if let Some(whole) = valued.whole(of).filter(|whole| !valued.has(*whole)) {
            let mut found = Vec::new();
            valued.needs(whole, &mut Vec::new(), &mut BTreeSet::new(), &mut found);
            needs.insert(of, found);
        }
    }
    let graph = Valueless { signed, needs };
    let circles = graph.cycles(graph.needs.keys().copied());
    let mut broken = BTreeMap::new();
    // The one a circle is found from holds its error, so each circle is shown.
    for (circle, why) in &circles {
        broken.extend(circle.first().map(|of| (*of, why.clone())));
    }
    for (circle, why) in circles {
        for of in circle {
            broken.entry(of).or_insert_with(|| why.clone());
        }
    }
    broken
}
