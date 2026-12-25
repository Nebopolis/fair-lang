//! Structural shape coherence across design folders: flags duplicate `record`
//! and `enum` shapes defined across folders so domain primitives have a single
//! canonical home imported via `use`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use fair_base::{DeclaredCode, FolderPath, Name, NodePath, Word};
use fair_names::symbols::Sym;
use fair_sema::model::declared::{Declared, kind};
use fair_syntax::NodeRef;
use fair_types::kind::TyId;

use crate::check::Report;
use crate::codes::ShapesCode;
use crate::finding::Found;
use crate::layer::Cx;
use crate::within::Subject;

/// What prevents a rule from stating a nontrivial domain law.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleShape {
    /// Its entire claim is trivial.
    Tautology,
    /// Some part is trivial, but another conjunct may state a claim.
    TautologicalSubexpression,
    /// It tests only ground calls.
    LiteralOnly,
}

impl RuleShape {
    /// The first shape error in check order. A rule may also fail the later literal check.
    #[must_use]
    pub fn first(rule: Declared<'_, kind::Rule>) -> Option<Self> {
        todo!()
    }

    fn tautology(rule: Declared<'_, kind::Rule>) -> Option<Self> {
        todo!()
    }

    fn literal(rule: Declared<'_, kind::Rule>) -> Option<Self> {
        todo!()
    }

    /// The check finding for this shape.
    #[must_use]
    pub fn code(self) -> &'static DeclaredCode {
        todo!()
    }
}

impl Word for RuleShape {
    fn word(&self) -> impl std::fmt::Display + '_ {
        todo!()
    }
}

/// What the shape coherence check finds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct DuplicateShape {
    /// Whether the duplicated shape is a `record` or an `enum`.
    kind: &'static str,
    /// The canonical declaration whose shape is duplicated.
    canonical: NodePath,
}

impl Found for DuplicateShape {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fair_base::words!(DuplicateShape: fair_deliver::FindingCites {
    DuplicateShape { kind, canonical } => [
        text(*kind), " duplicates the shape of ", cite(canonical),
        "; import it with `use` instead of redefining it",
    ],
});

/// A trivial tautology or reflexive equality `x = x` in a rule or callable.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Tautology {
    Rule { rule: NodePath },
    Callable { callable: NodePath },
}

impl Found for Tautology {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fair_base::words!(Tautology: fair_deliver::FindingCites {
    Tautology::Rule { rule } => [
        cite(rule),
        " states a tautology or constant branch condition; state a real postcondition or remove it",
    ],
    Tautology::Callable { callable } => [
        cite(callable),
        " contains a tautological subexpression or constant branch condition; state real behavior or remove it",
    ],
});

/// An internal record carrying `etc` without an external wire/observed marker.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct OpenRecord {
    record: NodePath,
}

impl Found for OpenRecord {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fair_base::words!(OpenRecord: fair_deliver::FindingCites {
    OpenRecord { record } => [
        cite(record),
        " uses `etc` without `via wire` or `via observed`; list all fields on internal records",
    ],
});

/// A `?` hole constant referenced by no non-tautological rule, transition, or function.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct UnusedHole {
    hole: NodePath,
}

impl Found for UnusedHole {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fair_base::words!(UnusedHole: fair_deliver::FindingCites {
    UnusedHole { hole } => [
        cite(hole),
        " is a `?` hole read by no non-tautological rule, transition, or function; wire it into behavior or remove it",
    ],
});

/// A function whose body is a degenerate boolean or unused-parameter wrapper.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct DegenerateFn {
    function: NodePath,
}

impl Found for DegenerateFn {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fair_base::words!(DegenerateFn: fair_deliver::FindingCites {
    DegenerateFn { function } => [
        cite(function),
        " is a constant-output match, degenerate boolean, or unused-parameter wrapper; model the real decision or remove it",
    ],
});

/// A non-`pub` standalone function acting as a detached boolean-flag truth table.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct BoolTable {
    function: NodePath,
}

impl Found for BoolTable {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fair_base::words!(BoolTable: fair_deliver::FindingCites {
    BoolTable { function } => [
        cite(function),
        " is a non-pub boolean truth table over 3 or more bool flags with no domain record, enum, map, set, or list parameter; model it over domain types",
    ],
});

/// A `must` rule whose `then` clause reduces to ground literal calls.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct LiteralRule {
    rule: NodePath,
}

impl Found for LiteralRule {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fair_base::words!(LiteralRule: fair_deliver::FindingCites {
    LiteralRule { rule } => [
        cite(rule),
        " reduces to ground literal calls with no domain, state, const, or used quantified variable; state a quantified domain law or remove it",
    ],
});

/// A non-header `#` comment in a `.fair` file.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct ProseComment;

impl Found for ProseComment {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fair_base::words!(ProseComment: fair_deliver::FindingCites {
    ProseComment => [
        "prose `#` comments are disallowed in `.fair` files; model the contract as `.fair` declarations, types, or rules",
    ],
});

/// Canonical structural signature of a `record` (sorted field names + types)
/// or an `enum` (sorted variant names + sorted payload field names + types).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Shape {
    Record(Vec<(Name, TyId)>),
    Enum(Vec<(Name, Vec<(Name, TyId)>)>),
}

impl Shape {
    fn kind_word(&self) -> &'static str {
        todo!()
    }

    fn member_count(&self) -> usize {
        todo!()
    }
}

/// One candidate declaration collected for duplicate-shape comparison.
struct Entry {
    at: NodeRef,
    folder: FolderPath,
    name: Name,
    path: NodePath,
}

/// Builds a map from each design folder to the set of folders it directly imports via `use`.
fn folder_imports(cx: &Cx<'_>) -> BTreeMap<FolderPath, BTreeSet<FolderPath>> {
    todo!()
}

/// Whether `from` imports `target` directly or transitively through `use` lines.
fn imports_reaches(
    imports: &BTreeMap<FolderPath, BTreeSet<FolderPath>>,
    from: &FolderPath,
    target: &FolderPath,
) -> bool {
    todo!()
}

/// Canonicalizes a record's fields, returning `None` when it has fewer than 2 fields
/// or any field failed typechecking.
fn record_shape(cx: &Cx<'_>, record: Declared<'_, kind::Record>) -> Option<Shape> {
    todo!()
}

/// Canonicalizes an enum's variants and payloads, returning `None` when it has fewer
/// than 2 variants or any payload failed typechecking.
fn enum_shape(cx: &Cx<'_>, enm: Declared<'_, kind::Enum>) -> Option<Shape> {
    todo!()
}

/// Checks for duplicate `record` and `enum` shapes across distinct design folders.
///
/// Two declarations in different folders with the exact same canonical shape are
/// flagged when either folder imports the other (directly or transitively), when
/// they share the same type name, or when the shape has at least 3 fields/variants.
/// This catches genuine vocabulary splits while avoiding false positives on small
/// coincidental 2-member shapes in unrelated domains.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Flags any non-header `#` comment in own design `.fair` files so specifications cannot hide in prose comments.
fn check_prose_comments(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Flags functions and inherent ops whose body is a constant-output match, constant
/// boolean, identity/negated single parameter, or ignores a declared parameter, and op
/// answers whose pattern-matching body returns the same constant literal on every arm.
fn check_degenerate_fns(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Flags non-`pub` standalone functions taking `>= 3` `bool` parameters and returning `bool`
/// with no domain `record`, `enum`, `map`, `set`, or `list` parameter.
fn check_detached_bool_tables(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Flags `must` rules whose `then` clause reduces to ground literal calls with no domain,
/// state, const, or meaningfully used quantified variable expressions.
fn check_literal_rules(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Flags rules with tautological `then` clauses, tautological subexpressions, or constant
/// branch conditions, and functions/op answers containing tautological subexpressions or
/// constant branch conditions.
fn check_tautologies(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Flags internal records carrying `etc` when not marked `via wire`, `via observed`, or `via world.below`.
fn check_open_records(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Flags `?` hole constants that no non-tautological rule, transition, or function reads.
fn check_unused_holes(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}
