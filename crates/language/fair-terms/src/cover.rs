//! Coverage over [`Build`]: whether the cases of a `match` take every value
//! and whether a value reaches each case (after Maranget's usefulness
//! algorithm).

use std::fmt;

use fair_base::{Cited, CitedText, Plainly, Render, TypedText};
use fair_lang_base::Reported;
use fair_names::symbols::{FieldId, Group as _, RecordId, Sym, VariantId};
use fair_types::Unifier;
use fair_types::kind::{Infer, OpenTy};
use fair_types::ways::built_by::Way;
use fair_types::ways::{Part, Unlisted, Ways};

use crate::build::Build;
use crate::forms::{Arm, Building, BuiltPat, Constructed, Pat, PatNum, Test, Written};

/// Witness values that no case of a `match` takes.
#[derive(Debug)]
pub struct Uncovered(Vec<CitedText<Cited>>);

impl TypedText for Uncovered {
    type Ref = Cited;

    fn render<T: Render<Cited> + ?Sized>(&self, out: &mut T) -> fmt::Result {
        out.text("no case takes ")?;
        for (at, one) in self.0.iter().enumerate() {
            if at > 0 {
                out.text(", ")?;
            }
            one.render(out)?;
        }
        Ok(())
    }
}

impl fmt::Display for Uncovered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Plainly(self).fmt(f)
    }
}

/// What pattern coverage finds for one match or case list.
#[derive(Debug)]
pub struct Cover {
    missing: Result<Option<Uncovered>, Reported>,
    unreached: Vec<usize>,
    undecided: Option<usize>,
}

impl Cover {
    /// Indices of cases no value reaches, in order.
    pub fn unreached(&self) -> impl Iterator<Item = usize> + '_ {
        self.unreached.iter().copied()
    }

    /// Index of the first partial-arm case coverage rests on, when undecided.
    #[must_use]
    pub const fn undecided(&self) -> Option<usize> {
        self.undecided
    }

    /// Witness values no case takes, or `Ok(None)` when exhaustive.
    ///
    /// # Errors
    /// A part type failed to list its ways while searching for a witness.
    pub const fn missing(&self) -> Result<Option<&Uncovered>, &Reported> {
        match &self.missing {
            Ok(missing) => Ok(missing.as_ref()),
            Err(why) => Err(why),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum CoverKey {
    Text(Box<str>),
    FromText(RecordId, Box<str>),
    Number(PatNum, Option<PatNum>),
    Named(Sym),
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Head {
    Variant(VariantId),
    None,
    Present(OpenTy),
    Truth(bool),
    Record(RecordId, Box<[OpenTy]>),
    Tuple(Box<[OpenTy]>),
    Nil,
    Cons(OpenTy),
    Arm(OpenTy),
}

impl Head {
    fn of(way: &Way<Infer>) -> Head {
        match way {
            Way::Variant(variant) => Head::Variant(*variant),
            Way::None => Head::None,
            Way::Present(of) => Head::Present(*of),
            Way::Truth(truth) => Head::Truth(*truth),
            Way::Record(record, args) => Head::Record(*record, args.clone()),
            Way::Tuple(elems) => Head::Tuple(elems.clone()),
            Way::Nil => Head::Nil,
            Way::Cons(of) => Head::Cons(*of),
            Way::Arm(of) => Head::Arm(*of),
        }
    }
}

#[derive(Clone)]
struct CoverWay {
    head: Head,
    parts: Vec<Part<Infer>>,
    by_parts: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum CPat {
    Wild,
    Ctor(Head, Vec<CPat>),
    Or(Vec<CPat>),
    Lit(CoverKey),
    Opaque,
    Part,
    Never,
}

impl CPat {
    fn within(self, head: Head) -> CPat {
        match self {
            CPat::Never => CPat::Never,
            inner @ (CPat::Wild
            | CPat::Ctor(..)
            | CPat::Or(_)
            | CPat::Lit(_)
            | CPat::Opaque
            | CPat::Part) => CPat::Ctor(head, vec![inner]),
        }
    }

    fn whole(&self) -> CPat {
        match self {
            CPat::Part => CPat::Wild,
            CPat::Ctor(head, args) => {
                CPat::Ctor(head.clone(), args.iter().map(CPat::whole).collect())
            }
            CPat::Or(alts) => CPat::Or(alts.iter().map(CPat::whole).collect()),
            CPat::Wild | CPat::Lit(_) | CPat::Opaque | CPat::Never => self.clone(),
        }
    }
}

type Rows = Vec<Vec<CPat>>;

#[derive(Clone)]
enum Witness {
    Any,
    Built(CoverWay, Vec<Witness>),
}

impl Witness {
    fn blank(&self) -> bool {
        match self {
            Witness::Any => true,
            Witness::Built(built, parts) => built.by_parts && parts.iter().all(Witness::blank),
        }
    }
}

fn or(alts: Vec<CPat>) -> CPat {
    let mut kept: Vec<CPat> = alts.into_iter().filter(|alt| *alt != CPat::Never).collect();
    match kept.len() {
        0 => CPat::Never,
        1 => kept.remove(0),
        _ => CPat::Or(kept),
    }
}

fn split(rows: &[Vec<CPat>]) -> Rows {
    let mut out = Vec::new();
    for row in rows {
        match row.split_first() {
            Some((CPat::Or(alts), rest)) => {
                let each: Rows = alts
                    .iter()
                    .map(|alt| {
                        std::iter::once(alt.clone())
                            .chain(rest.iter().cloned())
                            .collect()
                    })
                    .collect();
                out.extend(split(&each));
            }
            Some((CPat::Never | CPat::Opaque | CPat::Part, _)) => {}
            Some((CPat::Wild | CPat::Ctor(..) | CPat::Lit(_), _)) | None => out.push(row.clone()),
        }
    }
    out
}

fn specialize(rows: &[Vec<CPat>], ctor: &Head, arity: usize) -> Rows {
    let mut out = Vec::new();
    for row in rows {
        let Some((head, rest)) = row.split_first() else {
            continue;
        };
        let mut first = match head {
            CPat::Ctor(built, args) if built == ctor => args.clone(),
            CPat::Wild => vec![CPat::Wild; arity],
            CPat::Ctor(..)
            | CPat::Or(_)
            | CPat::Lit(_)
            | CPat::Opaque
            | CPat::Part
            | CPat::Never => continue,
        };
        first.extend_from_slice(rest);
        out.push(first);
    }
    out
}

fn default_rows(rows: &[Vec<CPat>], key: Option<&CoverKey>) -> Rows {
    let takes = |head: &CPat| match head {
        CPat::Wild => true,
        CPat::Lit(had) => key == Some(had),
        CPat::Ctor(..) | CPat::Or(_) | CPat::Opaque | CPat::Part | CPat::Never => false,
    };
    rows.iter()
        .filter_map(|row| {
            let (head, rest) = row.split_first()?;
            takes(head).then(|| rest.to_vec())
        })
        .collect()
}

fn heads(rows: &[Vec<CPat>], ctor: &Head) -> bool {
    rows.iter()
        .any(|row| matches!(row.first(), Some(CPat::Ctor(had, _)) if had == ctor))
}

fn complete(rows: &[Vec<CPat>], ways: &[CoverWay]) -> bool {
    ways.iter().all(|built| heads(rows, &built.head))
}

pub(crate) struct CoverCtx<'c, 'u, 's> {
    pub(crate) build: &'c Build,
    pub(crate) types: &'c mut Unifier<'u, 's>,
}

impl CoverCtx<'_, '_, '_> {
    fn listed(&mut self, ty: OpenTy) -> (OpenTy, Result<Ways<Infer>, Unlisted>) {
        let ty = self.types.peel_refined(ty);
        let ways = self.types.ways(ty);
        (ty, ways)
    }

    fn ways(&mut self, ty: OpenTy) -> Result<Vec<CoverWay>, Unlisted> {
        let ty = self.types.peel_refined(ty);
        let built = self.types.ways_with_parts(ty)?;
        let built: Vec<CoverWay> = built
            .into_iter()
            .map(|(way, parts)| CoverWay {
                head: Head::of(&way),
                by_parts: way.says_only_by_parts(),
                parts,
            })
            .collect();
        if built.is_empty() {
            return Err(Unlisted::Open);
        }
        Ok(built)
    }

    fn lower_in(&mut self, ty: OpenTy, want: OpenTy) -> Result<CPat, Reported> {
        if self.types.within(ty, want) {
            return Ok(CPat::Wild);
        }
        let (a, b) = (self.types.settle(ty), self.types.settle(want));
        if self.types.apart(a, b).disjoint()? {
            return Ok(CPat::Never);
        }
        let Ok(ways) = self.ways(ty) else {
            return Ok(CPat::Part);
        };
        let mut alts = Vec::new();
        for built in ways {
            let taken = |ctx: &mut Self, alone: OpenTy| {
                Ok(if ctx.types.within(alone, want) {
                    CPat::Ctor(built.head.clone(), vec![CPat::Wild; built.parts.len()])
                } else if ctx.types.apart(alone, want).disjoint()? {
                    CPat::Never
                } else {
                    CPat::Part
                })
            };
            alts.push(match &built.head {
                Head::Present(inner) | Head::Arm(inner) => {
                    self.lower_in(*inner, want)?.within(built.head.clone())
                }
                Head::None => {
                    let none = self.types.open_mut().none();
                    taken(self, none)?
                }
                Head::Variant(variant) => {
                    // The variant of the enum matched, at its own type arguments.
                    let alone = self.types.variant_split(ty, *variant, true);
                    let alone = alone.unwrap_or_else(|| self.types.variant_ty(*variant).0);
                    taken(self, alone)?
                }
                Head::Truth(_) | Head::Record(..) | Head::Tuple(_) | Head::Nil | Head::Cons(_) => {
                    CPat::Part
                }
            });
        }
        Ok(or(alts))
    }

    fn lower(&mut self, pat: BuiltPat, ty: OpenTy) -> Result<CPat, Reported> {
        let pattern = self.build.pats.get(pat.0).kind.clone();
        match &pattern {
            Pat::Wild | Pat::Bind(_) => Ok(CPat::Wild),
            Pat::Any(alts) => {
                let mut each = Vec::with_capacity(alts.len());
                for alt in alts {
                    each.push(self.lower(*alt, ty)?);
                }
                Ok(or(each))
            }
            Pat::Test(test, _) => {
                let (ty, ways) = self.listed(ty);
                let ways = match ways {
                    Ok(ways) => ways.each.iter().map(Head::of).collect(),
                    Err(_) => Vec::new(),
                };
                Covered {
                    ctx: self,
                    pat,
                    against: Against::of(ty, ways),
                }
                .read(test)
            }
            Pat::Error(why) => Err(why.clone()),
        }
    }

    fn lower_built(
        &mut self,
        ty: OpenTy,
        head: &Head,
        fields: &[(FieldId, BuiltPat)],
    ) -> Result<CPat, Reported> {
        let built = match self.ways(ty) {
            Ok(ways) => ways.into_iter().find(|built| built.head == *head),
            Err(unlisted) => match unlisted {
                Unlisted::Open => None,
                Unlisted::Broken(_) => return Ok(CPat::Opaque),
            },
        };
        let Some(built) = built else {
            return Ok(CPat::Never);
        };
        // A pattern of a record that several records are read as names the
        // field of one of them: each has it under one name.
        let symbols = self.types.tables().0.names().symbols();
        let name = |field: FieldId| symbols.get(field.symbol()).name();
        let mut tests: Vec<Option<BuiltPat>> = vec![None; built.parts.len()];
        for (asked, pat) in fields {
            let at = (built.parts.iter())
                .position(|(field, _)| field.is_some_and(|field| name(field) == name(*asked)));
            match at.and_then(|at| tests.get_mut(at)) {
                Some(test) => *test = Some(*pat),
                None => return Ok(CPat::Part),
            }
        }
        let mut each = Vec::with_capacity(built.parts.len());
        for ((_, ty), test) in built.parts.into_iter().zip(tests) {
            each.push(match test {
                Some(pat) => self.lower(pat, ty)?,
                None => CPat::Wild,
            });
        }
        Ok(CPat::Ctor(built.head, each))
    }

    fn witnessed(&mut self, witness: &Witness) -> CitedText<Cited> {
        let Witness::Built(built, parts) = witness else {
            return CitedText::from("_");
        };
        let any = parts.iter().all(Witness::blank);
        let shown: Vec<CitedText<Cited>> = parts.iter().map(|part| self.witnessed(part)).collect();
        let symbols = self.types.tables().0.names().symbols();
        let fields = (!any).then(|| {
            let mut out = CitedText::new();
            let each = built.parts.iter().zip(parts.iter().zip(&shown));
            for (at, ((field, _), (_, text))) in
                each.filter(|(_, (part, _))| !part.blank()).enumerate()
            {
                if at > 0 {
                    out = out.text(", ");
                }
                out = match field {
                    Some(field) => out.cite(symbols.path(field.symbol())),
                    None => out.text("_"),
                };
                out = out.text(" = ").then(text);
            }
            out
        });
        let first = parts
            .first()
            .zip(shown.first())
            .filter(|(part, _)| !part.blank())
            .map(|(_, text)| text.clone());
        WitnessWords {
            ctx: self,
            fields,
            parts,
            shown: &shown,
            first,
        }
        .words(&built.head)
    }

    fn missing(
        &mut self,
        rows: &[Vec<CPat>],
        tys: &[OpenTy],
    ) -> Result<Option<Uncovered>, Reported> {
        let found = self.witness(rows, tys)?;
        Ok(found.map(|each| Uncovered(each.iter().map(|one| self.witnessed(one)).collect())))
    }

    fn witness(
        &mut self,
        rows: &[Vec<CPat>],
        tys: &[OpenTy],
    ) -> Result<Option<Vec<Witness>>, Reported> {
        let Some((ty, rest)) = tys.split_first() else {
            return Ok(rows.is_empty().then(Vec::new));
        };
        let rows = split(rows);
        let ways = self.ways(*ty);
        if let Ok(ways) = &ways
            && complete(&rows, ways)
        {
            for built in ways {
                let arity = built.parts.len();
                let inner = built.parts.iter().map(|(_, ty)| *ty);
                let tys: Vec<OpenTy> = inner.chain(rest.iter().copied()).collect();
                let under = specialize(&rows, &built.head, arity);
                if let Some(mut found) = self.witness(&under, &tys)? {
                    let tail = found.split_off(arity.min(found.len()));
                    let head = Witness::Built(built.clone(), found);
                    return Ok(Some(std::iter::once(head).chain(tail).collect()));
                }
            }
            return Ok(None);
        }
        let Some(mut found) = self.witness(&default_rows(&rows, None), rest)? else {
            return Ok(None);
        };
        let head = match ways {
            Ok(ways) => match ways.into_iter().find(|built| !heads(&rows, &built.head)) {
                Some(built) => {
                    let parts = vec![Witness::Any; built.parts.len()];
                    Witness::Built(built, parts)
                }
                None => Witness::Any,
            },
            Err(unlisted) => match unlisted {
                Unlisted::Open => Witness::Any,
                Unlisted::Broken(why) => return Err(why),
            },
        };
        found.insert(0, head);
        Ok(Some(found))
    }

    fn useful(&mut self, rows: &[Vec<CPat>], query: &[CPat], tys: &[OpenTy]) -> bool {
        let (Some((head, query_rest)), Some((ty, tys_rest))) =
            (query.split_first(), tys.split_first())
        else {
            return rows.is_empty();
        };
        let rows = split(rows);
        let under = |ctx: &mut Self, ctor: &Head, args: Vec<CPat>, parts: Vec<OpenTy>| {
            let query: Vec<CPat> = args.into_iter().chain(query_rest.iter().cloned()).collect();
            let tys: Vec<OpenTy> = parts.into_iter().chain(tys_rest.iter().copied()).collect();
            let arity = query.len() - query_rest.len();
            ctx.useful(&specialize(&rows, ctor, arity), &query, &tys)
        };
        match head {
            CPat::Never => false,
            CPat::Or(alts) => alts.iter().any(|alt| {
                let query: Vec<CPat> = std::iter::once(alt.clone())
                    .chain(query_rest.iter().cloned())
                    .collect();
                self.useful(&rows, &query, tys)
            }),
            CPat::Ctor(ctor, args) => {
                let built = match self.ways(*ty) {
                    Ok(ways) => ways.into_iter().find(|built| built.head == *ctor),
                    Err(_) => None,
                };
                let parts: Vec<OpenTy> = match built {
                    Some(built) => built.parts.iter().map(|(_, ty)| *ty).collect(),
                    None => args.iter().map(|_| *ty).collect(),
                };
                under(self, ctor, args.clone(), parts)
            }
            CPat::Lit(key) => self.useful(&default_rows(&rows, Some(key)), query_rest, tys_rest),
            CPat::Wild | CPat::Opaque | CPat::Part => match self.ways(*ty) {
                Ok(ways) if complete(&rows, &ways) => ways.into_iter().any(|built| {
                    let parts: Vec<OpenTy> = built.parts.iter().map(|(_, ty)| *ty).collect();
                    under(self, &built.head, vec![CPat::Wild; parts.len()], parts)
                }),
                Ok(_) | Err(_) => self.useful(&default_rows(&rows, None), query_rest, tys_rest),
            },
        }
    }

    pub(crate) fn cover(
        &mut self,
        tys: &[OpenTy],
        arms: &[Arm<Building>],
    ) -> Result<Cover, Reported> {
        let mut above: Rows = Vec::new();
        let mut unreached = Vec::new();
        let mut places = Vec::new();
        for (place, arm) in arms.iter().enumerate() {
            let lowered: Vec<CPat> = if arm.pats.is_empty() {
                vec![CPat::Wild; tys.len()]
            } else {
                arm.pats
                    .iter()
                    .zip(tys)
                    .map(|(pat, ty)| self.lower(*pat, *ty))
                    .collect::<Result<Vec<_>, _>>()?
            };
            if !self.useful(&above, &lowered, tys) {
                unreached.push(place);
            }
            if arm.when.is_none() {
                above.push(lowered);
                places.push(place);
            }
        }
        let missing = self.missing(&above, tys);
        let whole: Rows = above
            .iter()
            .map(|row| row.iter().map(CPat::whole).collect())
            .collect();
        let undecided = match &missing {
            Ok(Some(_)) if matches!(self.missing(&whole, tys), Ok(None)) => {
                let parted = above.iter().zip(&whole).position(|(row, all)| row != all);
                parted.and_then(|at| places.get(at).copied())
            }
            Ok(Some(_) | None) | Err(_) => None,
        };
        Ok(Cover {
            missing,
            unreached,
            undecided,
        })
    }
}

struct Against {
    ty: OpenTy,
    present: Option<OpenTy>,
    arms: Vec<OpenTy>,
    record: Option<(RecordId, Box<[OpenTy]>)>,
    tuple: Option<Box<[OpenTy]>>,
    member: Option<OpenTy>,
    none: bool,
    truth: bool,
}

impl Against {
    fn of(ty: OpenTy, ways: Vec<Head>) -> Against {
        let alone = ways.len() == 1;
        let mut against = Against {
            ty,
            present: None,
            arms: Vec::new(),
            record: None,
            tuple: None,
            member: None,
            none: false,
            truth: false,
        };
        for head in ways {
            match head {
                Head::Present(of) => against.present = against.present.or(Some(of)),
                Head::Arm(arm) => against.arms.push(arm),
                Head::Record(record, args) => {
                    against.record = against.record.take().or(Some((record, args)));
                }
                Head::Tuple(elems) => {
                    against.tuple = against.tuple.take().or(Some(elems));
                }
                Head::Cons(of) => against.member = against.member.or(Some(of)),
                Head::None => against.none = alone,
                Head::Truth(_) => against.truth = true,
                Head::Variant(_) | Head::Nil => {}
            }
        }
        against
    }
}

struct Covered<'v, 'c, 'u, 's> {
    ctx: &'v mut CoverCtx<'c, 'u, 's>,
    pat: BuiltPat,
    against: Against,
}

struct WitnessWords<'v, 'c, 'u, 's, 'w> {
    ctx: &'v mut CoverCtx<'c, 'u, 's>,
    fields: Option<CitedText<Cited>>,
    parts: &'w [Witness],
    shown: &'w [CitedText<Cited>],
    first: Option<CitedText<Cited>>,
}

impl WitnessWords<'_, '_, '_, '_, '_> {
    fn words(&mut self, head: &Head) -> CitedText<Cited> {
        match head {
            Head::Variant(variant) => {
                let symbols = self.ctx.types.tables().0.names().symbols();
                let name = CitedText::new().cite(symbols.path(variant.symbol()));
                match &self.fields {
                    None => name,
                    Some(fields) => name.text(" { ").then(fields).text(", etc }"),
                }
            }
            Head::None => CitedText::from("none"),
            Head::Truth(truth) => CitedText::from(if *truth { "true" } else { "false" }),
            Head::Record(..) => match &self.fields {
                None => CitedText::from("_"),
                Some(fields) => CitedText::new().text("_ { ").then(fields).text(", etc }"),
            },
            Head::Tuple(_) => {
                let mut out = CitedText::from("(");
                for (at, part) in self.shown.iter().enumerate() {
                    if at > 0 {
                        out = out.text(", ");
                    }
                    out = out.then(part);
                }
                out.text(")")
            }
            Head::Nil => CitedText::from("[]"),
            Head::Cons(_) => match (self.parts, self.shown) {
                ([_, Witness::Built(rest, _)], [first, _]) if rest.head == Head::Nil => {
                    CitedText::new().text("[").then(first).text("]")
                }
                (_, [first, ..]) => CitedText::new().text("[").then(first).text(", etc]"),
                (_, []) => CitedText::from("[_, etc]"),
            },
            Head::Present(_) => self
                .first
                .take()
                .unwrap_or_else(|| CitedText::from("a value that is not none")),
            Head::Arm(arm) => match self.first.take() {
                Some(part) => part,
                None => CitedText::new().text("∈ ").then(&self.ctx.types.said(*arm)),
            },
        }
    }
}

impl Covered<'_, '_, '_, '_> {
    fn through(
        &mut self,
        none: bool,
        form: impl FnOnce(&mut Self) -> Result<CPat, Reported>,
    ) -> Result<CPat, Reported> {
        if let Some(of) = self.against.present {
            if none {
                return Ok(CPat::Ctor(Head::None, Vec::new()));
            }
            return Ok(self.ctx.lower(self.pat, of)?.within(Head::Present(of)));
        }
        let arms = self.against.arms.clone();
        if arms.is_empty() {
            return form(self);
        }
        let mut alts = Vec::with_capacity(arms.len());
        for arm in arms {
            alts.push(self.ctx.lower(self.pat, arm)?.within(Head::Arm(arm)));
        }
        Ok(or(alts))
    }

    fn read(&mut self, test: &Test<Building>) -> Result<CPat, Reported> {
        match test {
            Test::InType(_, want) => self.ctx.lower_in(self.against.ty, *want),
            Test::Written(written) => self.through(matches!(written, Written::None), |covered| {
                let against = &covered.against;
                Ok(cover_written(written, against.none, against.truth))
            }),
            Test::Number(low, high) => {
                let key = CoverKey::Number(*low, *high);
                self.through(false, |_| Ok(CPat::Lit(key)))
            }
            Test::Value(term) => self.through(false, |covered| {
                let term_ref = covered.ctx.build.term_ref(*term);
                if let Some(named) = term_ref.named_atom() {
                    return Ok(CPat::Lit(CoverKey::Named(named)));
                }
                if let Some((record, text)) = term_ref.as_from_text_lit() {
                    return Ok(CPat::Lit(CoverKey::FromText(record, text)));
                }
                Ok(CPat::Opaque)
            }),
            Test::Arm(Constructed::Variant(variant), fields) => self.through(false, |covered| {
                let head = Head::Variant(*variant);
                covered.ctx.lower_built(covered.against.ty, &head, fields)
            }),
            Test::Arm(Constructed::Record(of), fields) => self.through(false, |covered| {
                let (ty, of) = (covered.against.ty, *of);
                let Some(had) = covered.against.record.clone() else {
                    return Ok(CPat::Never);
                };
                let asked = covered.ctx.types.args_of(of);
                let asked = covered.ctx.types.open_mut().record(of, asked);
                if had.0 != of && !covered.ctx.types.within(ty, asked) {
                    return Ok(CPat::Never);
                }
                covered
                    .ctx
                    .lower_built(ty, &Head::Record(had.0, had.1), fields)
            }),
            Test::List(items, rest) => self.through(false, |covered| {
                let Some(of) = covered.against.member else {
                    return Ok(CPat::Never);
                };
                let mut whole = match rest {
                    Some(rest_pat) => covered.ctx.lower(*rest_pat, covered.against.ty)?,
                    None => CPat::Ctor(Head::Nil, Vec::new()),
                };
                for item in items.iter().rev() {
                    whole = CPat::Ctor(Head::Cons(of), vec![covered.ctx.lower(*item, of)?, whole]);
                }
                Ok(whole)
            }),
            Test::Tuple(items) => self.through(false, |covered| {
                let Some(elems) = covered.against.tuple.clone() else {
                    return Ok(CPat::Never);
                };
                if elems.len() != items.len() {
                    return Ok(CPat::Never);
                }
                let mut args = Vec::with_capacity(items.len());
                for (&pat, &el_ty) in items.iter().zip(elems.iter()) {
                    args.push(covered.ctx.lower(pat, el_ty)?);
                }
                Ok(CPat::Ctor(Head::Tuple(elems), args))
            }),
        }
    }
}

fn cover_written(written: &Written<Building>, none: bool, truth: bool) -> CPat {
    match written {
        Written::None => {
            if none {
                CPat::Ctor(Head::None, Vec::new())
            } else {
                CPat::Never
            }
        }
        Written::Truth(value) => {
            if truth {
                CPat::Ctor(Head::Truth(*value), Vec::new())
            } else {
                CPat::Never
            }
        }
        Written::Text(text) => CPat::Lit(CoverKey::Text(text.clone())),
        Written::Number(_)
        | Written::Template(_)
        | Written::Name(_)
        | Written::Member(_)
        | Written::Type(_)
        | Written::Check(_)
        | Written::EmptyMap => CPat::Never,
    }
}
