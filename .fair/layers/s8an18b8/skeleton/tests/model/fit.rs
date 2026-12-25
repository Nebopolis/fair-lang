//! The one relation between two types, read over a design: what fits, joins and is apart.

use std::collections::BTreeSet;

use fair_base::Name;
use fair_names::language::NodeKind;
use fair_names::layer::Files;
use fair_names::symbols::{AliasId, EnumId, Group as _, RecordId, TypeParamId, UnitId, VariantId};
use fair_types::SignedFiles;
use fair_types::asks::RefineId;
use fair_types::fit::{Answer, Fit};
use fair_types::kind::{Base, Chars, Holes, Infer, NameTarget, OpenTypes, RefTy, TyId, TypeOf};
use fair_types::num::NumBase;

use crate::common::design;

/// The types of the world, in one open arena over the kept types of its design.
struct World {
    types: OpenTypes,
    signed: SignedFiles,
    files: Files,
    pool: Vec<TyId<Infer>>,
    /// The lists and the sets the pool holds.
    lists: BTreeSet<TyId<Infer>>,
    sets: BTreeSet<TyId<Infer>>,
    int: TyId<Infer>,
    g: RecordId,
    w: RecordId,
}

fn name(name: &str) -> Name {
    todo!()
}

/// The declarations of the world, each at the top folder: records `a`,
/// `b` that takes from `a`, `c` that takes from `b`, `g[T]`, `h` that
/// takes from `g[int]`, `w[T]` that takes from `g[list[T]]` and `p[Q]`,
/// two enums, two units and two opaque types.
const WORLD: &str = "\
# fair
record a {} where 1 > 0
record b { ...a } where 1 > 0
record c { ...b }
record g[T] {}
record h { ...g[int] }
record w[T] { ...g[list[T]] }
record p[Q] {}
enum e = v1 | v2 | v3
enum f = f1
unit u1
unit u2
type o1
type o2
";

/// Records `a`, `b` that takes from `a`, `c` that takes from `b`,
/// `g[T]`, `h` that takes from `g[int]` and `w[T]` that takes from
/// `g[list[T]]`, two enums, two units, two refinements, a type
/// parameter and the reference types, with every type built of them
/// two forms deep.
#[expect(
    clippy::many_single_char_names,
    reason = "each record, enum and unit is bound by the name the world gives it, in one list"
)]
fn world() -> World {
    todo!()
}

#[test]
fn the_relation_keeps_its_laws_over_every_pair_of_generated_types() {
    todo!()
}

#[test]
fn a_variable_leaves_the_answer_open_and_names_what_would_settle_it() {
    todo!()
}

#[test]
fn asks_collects_nested_generic_instantiation_refinements() {
    todo!()
}
