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
        todo!()
    }
}

impl fmt::Display for Uncovered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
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
        todo!()
    }

    /// Index of the first partial-arm case coverage rests on, when undecided.
    #[must_use]
    pub const fn undecided(&self) -> Option<usize> {
        todo!()
    }

    /// Witness values no case takes, or `Ok(None)` when exhaustive.
    ///
    /// # Errors
    /// A part type failed to list its ways while searching for a witness.
    pub const fn missing(&self) -> Result<Option<&Uncovered>, &Reported> {
        todo!()
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum CoverKey {
    Text(Box<str>),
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
        todo!()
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
        todo!()
    }

    fn whole(&self) -> CPat {
        todo!()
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
        todo!()
    }
}

fn or(alts: Vec<CPat>) -> CPat {
    todo!()
}

fn split(rows: &[Vec<CPat>]) -> Rows {
    todo!()
}

fn specialize(rows: &[Vec<CPat>], ctor: &Head, arity: usize) -> Rows {
    todo!()
}

fn default_rows(rows: &[Vec<CPat>], key: Option<&CoverKey>) -> Rows {
    todo!()
}

fn heads(rows: &[Vec<CPat>], ctor: &Head) -> bool {
    todo!()
}

fn complete(rows: &[Vec<CPat>], ways: &[CoverWay]) -> bool {
    todo!()
}

pub(crate) struct CoverCtx<'c, 'u, 's> {
    pub(crate) build: &'c Build,
    pub(crate) types: &'c mut Unifier<'u, 's>,
}

impl CoverCtx<'_, '_, '_> {
    fn listed(&mut self, ty: OpenTy) -> (OpenTy, Result<Ways<Infer>, Unlisted>) {
        todo!()
    }

    fn ways(&mut self, ty: OpenTy) -> Result<Vec<CoverWay>, Unlisted> {
        todo!()
    }

    fn lower_in(&mut self, ty: OpenTy, want: OpenTy) -> Result<CPat, Reported> {
        todo!()
    }

    fn lower(&mut self, pat: BuiltPat, ty: OpenTy) -> Result<CPat, Reported> {
        todo!()
    }

    fn lower_built(
        &mut self,
        ty: OpenTy,
        head: &Head,
        fields: &[(FieldId, BuiltPat)],
    ) -> Result<CPat, Reported> {
        todo!()
    }

    fn witnessed(&mut self, witness: &Witness) -> CitedText<Cited> {
        todo!()
    }

    fn missing(
        &mut self,
        rows: &[Vec<CPat>],
        tys: &[OpenTy],
    ) -> Result<Option<Uncovered>, Reported> {
        todo!()
    }

    fn witness(
        &mut self,
        rows: &[Vec<CPat>],
        tys: &[OpenTy],
    ) -> Result<Option<Vec<Witness>>, Reported> {
        todo!()
    }

    fn useful(&mut self, rows: &[Vec<CPat>], query: &[CPat], tys: &[OpenTy]) -> bool {
        todo!()
    }

    pub(crate) fn cover(
        &mut self,
        tys: &[OpenTy],
        arms: &[Arm<Building>],
    ) -> Result<Cover, Reported> {
        todo!()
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
        todo!()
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
        todo!()
    }
}

impl Covered<'_, '_, '_, '_> {
    fn through(
        &mut self,
        none: bool,
        form: impl FnOnce(&mut Self) -> Result<CPat, Reported>,
    ) -> Result<CPat, Reported> {
        todo!()
    }

    fn read(&mut self, test: &Test<Building>) -> Result<CPat, Reported> {
        todo!()
    }
}

fn cover_written(written: &Written<Building>, none: bool, truth: bool) -> CPat {
    todo!()
}
