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
        Self::tautology(rule).or_else(|| Self::literal(rule))
    }

    fn tautology(rule: Declared<'_, kind::Rule>) -> Option<Self> {
        if rule.is_tautology() {
            Some(Self::Tautology)
        } else {
            rule.has_tautological_subexpr()
                .then_some(Self::TautologicalSubexpression)
        }
    }

    fn literal(rule: Declared<'_, kind::Rule>) -> Option<Self> {
        rule.is_literal_only().then_some(Self::LiteralOnly)
    }

    /// The check finding for this shape.
    #[must_use]
    pub fn code(self) -> &'static DeclaredCode {
        match self {
            Self::Tautology | Self::TautologicalSubexpression => ShapesCode::Tautology.declared(),
            Self::LiteralOnly => ShapesCode::LiteralRule.declared(),
        }
    }
}

impl Word for RuleShape {
    fn word(&self) -> impl std::fmt::Display + '_ {
        self.code().word()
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
        ShapesCode::Duplicate.declared()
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
        RuleShape::Tautology.code()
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
        ShapesCode::OpenRecord.declared()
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
        ShapesCode::UnusedHole.declared()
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
        ShapesCode::DegenerateFn.declared()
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
        ShapesCode::BoolTable.declared()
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
        RuleShape::LiteralOnly.code()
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
        ShapesCode::ProseComment.declared()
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
        match self {
            Shape::Record(_) => "record",
            Shape::Enum(_) => "enum",
        }
    }

    fn member_count(&self) -> usize {
        match self {
            Shape::Record(fields) => fields.len(),
            Shape::Enum(variants) => variants.len(),
        }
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
    let files = cx.signed().names();
    let mut map: BTreeMap<FolderPath, BTreeSet<FolderPath>> = BTreeMap::new();
    for module in cx.declared_by_design::<kind::Module>() {
        let Some(folder) = files.folder_of(module.id()) else {
            continue;
        };
        let imported: BTreeSet<FolderPath> = files.imported(&folder).into_iter().collect();
        map.insert(folder, imported);
    }
    map
}

/// Whether `from` imports `target` directly or transitively through `use` lines.
fn imports_reaches(
    imports: &BTreeMap<FolderPath, BTreeSet<FolderPath>>,
    from: &FolderPath,
    target: &FolderPath,
) -> bool {
    let mut seen = BTreeSet::new();
    let mut queue = VecDeque::new();
    if let Some(direct) = imports.get(from) {
        for next in direct {
            if next == target {
                return true;
            }
            if seen.insert(next) {
                queue.push_back(next);
            }
        }
    }
    while let Some(curr) = queue.pop_front() {
        let Some(direct) = imports.get(curr) else {
            continue;
        };
        for next in direct {
            if next == target {
                return true;
            }
            if seen.insert(next) {
                queue.push_back(next);
            }
        }
    }
    false
}

/// Canonicalizes a record's fields, returning `None` when it has fewer than 2 fields
/// or any field failed typechecking.
fn record_shape(cx: &Cx<'_>, record: Declared<'_, kind::Record>) -> Option<Shape> {
    let sigs = cx.signed().sigs();
    let mut fields = Vec::new();
    for field in record.fields() {
        let ty = *sigs.of(field.id()).ok()?;
        fields.push((field.name().clone(), ty));
    }
    if fields.len() < 2 {
        return None;
    }
    fields.sort_by(|(a, _), (b, _)| a.cmp(b));
    Some(Shape::Record(fields))
}

/// Canonicalizes an enum's variants and payloads, returning `None` when it has fewer
/// than 2 variants or any payload failed typechecking.
fn enum_shape(cx: &Cx<'_>, enm: Declared<'_, kind::Enum>) -> Option<Shape> {
    let signed = cx.signed();
    let symbols = signed.names().symbols();
    let sigs = signed.sigs();
    let raw = symbols.variants(enm.id());
    if raw.len() < 2 {
        return None;
    }
    let mut variants = Vec::with_capacity(raw.len());
    for &variant in raw {
        let name = symbols.get(Sym::from(variant)).name().clone();
        let payload = sigs.payload(variant).ok()?;
        let mut fields: Vec<(Name, TyId)> = payload
            .into_iter()
            .map(|(fid, ty)| (symbols.get(Sym::from(fid)).name().clone(), ty))
            .collect();
        fields.sort_by(|(a, _), (b, _)| a.cmp(b));
        variants.push((name, fields));
    }
    variants.sort_by(|(a, _), (b, _)| a.cmp(b));
    Some(Shape::Enum(variants))
}

/// Checks for duplicate `record` and `enum` shapes across distinct design folders.
///
/// Two declarations in different folders with the exact same canonical shape are
/// flagged when either folder imports the other (directly or transitively), when
/// they share the same type name, or when the shape has at least 3 fields/variants.
/// This catches genuine vocabulary splits while avoiding false positives on small
/// coincidental 2-member shapes in unrelated domains.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let files = cx.signed().names();
    let mut by_shape: BTreeMap<Shape, Vec<Entry>> = BTreeMap::new();

    for record in cx.declared_by_design::<kind::Record>() {
        let (Some(at), Some(folder)) = (record.at(), files.folder_of(record.module().id())) else {
            continue;
        };
        let Some(shape) = record_shape(cx, record) else {
            continue;
        };
        by_shape.entry(shape).or_default().push(Entry {
            at,
            folder,
            name: record.name().clone(),
            path: record.path(),
        });
    }

    for enm in cx.declared_by_design::<kind::Enum>() {
        let (Some(at), Some(folder)) = (enm.at(), files.folder_of(enm.module().id())) else {
            continue;
        };
        let Some(shape) = enum_shape(cx, enm) else {
            continue;
        };
        by_shape.entry(shape).or_default().push(Entry {
            at,
            folder,
            name: enm.name().clone(),
            path: enm.path(),
        });
    }

    let imports = folder_imports(cx);

    for (shape, mut entries) in by_shape {
        if entries.len() < 2 {
            continue;
        }
        entries.sort_by(|a, b| a.folder.cmp(&b.folder).then_with(|| a.path.cmp(&b.path)));
        let kind_word = shape.kind_word();
        let big_shape = shape.member_count() >= 3;
        let mut reported = BTreeSet::new();

        for i in 0..entries.len() {
            for j in (i + 1)..entries.len() {
                let (a, b) = (&entries[i], &entries[j]);
                if a.folder == b.folder {
                    continue;
                }
                let b_imports_a = imports_reaches(&imports, &b.folder, &a.folder);
                let a_imports_b = imports_reaches(&imports, &a.folder, &b.folder);
                let related = b_imports_a || a_imports_b || a.name == b.name || big_shape;
                if !related {
                    continue;
                }
                let (dup, canonical) = if a_imports_b && !b_imports_a {
                    (a, b)
                } else {
                    (b, a)
                };
                if reported.insert(dup.at) {
                    out.say(
                        (dup.at, Subject::WHOLE),
                        &DuplicateShape {
                            kind: kind_word,
                            canonical: canonical.path.clone(),
                        },
                    );
                }
            }
        }
    }

    check_tautologies(cx, out);
    check_degenerate_fns(cx, out);
    check_detached_bool_tables(cx, out);
    check_literal_rules(cx, out);
    check_open_records(cx, out);
    check_unused_holes(cx, out);
    check_prose_comments(cx, out);
}

/// Flags any non-header `#` comment in own design `.fair` files so specifications cannot hide in prose comments.
fn check_prose_comments(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for (_, source) in cx.signed().names().files().parsed().sources() {
        for &span in source.file().comments() {
            out.say_at(span, &ProseComment);
        }
    }
}

/// Flags functions and inherent ops whose body is a constant-output match, constant
/// boolean, identity/negated single parameter, or ignores a declared parameter, and op
/// answers whose pattern-matching body returns the same constant literal on every arm.
fn check_degenerate_fns(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for function in cx.declared_by_design::<kind::Fn>() {
        if function.is_degenerate()
            && let Some(at) = function.at()
        {
            out.say(
                (at, Subject::WHOLE),
                &DegenerateFn {
                    function: function.path(),
                },
            );
        }
    }
    for answer in cx.declared_by_design::<kind::Answer>() {
        if Declared::<kind::CallableDecl>::from(answer).has_constant_output_match()
            && let Some(at) = answer.at()
        {
            out.say(
                (at, Subject::WHOLE),
                &DegenerateFn {
                    function: answer.path(),
                },
            );
        }
    }
    for method in cx.declared_by_design::<kind::Method>() {
        if method.is_degenerate()
            && let Some(at) = method.at()
        {
            out.say(
                (at, Subject::WHOLE),
                &DegenerateFn {
                    function: method.path(),
                },
            );
        }
    }
}

/// Flags non-`pub` standalone functions taking `>= 3` `bool` parameters and returning `bool`
/// with no domain `record`, `enum`, `map`, `set`, or `list` parameter.
fn check_detached_bool_tables(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for function in cx.declared_by_design::<kind::Fn>() {
        if function.is_detached_bool_table()
            && let Some(at) = function.at()
        {
            out.say(
                (at, Subject::WHOLE),
                &BoolTable {
                    function: function.path(),
                },
            );
        }
    }
}

/// Flags `must` rules whose `then` clause reduces to ground literal calls with no domain,
/// state, const, or meaningfully used quantified variable expressions.
fn check_literal_rules(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for rule in cx.declared_by_design::<kind::Rule>() {
        if RuleShape::literal(rule).is_some()
            && let Some(at) = rule.at()
        {
            out.say((at, Subject::WHOLE), &LiteralRule { rule: rule.path() });
        }
    }
}

/// Flags rules with tautological `then` clauses, tautological subexpressions, or constant
/// branch conditions, and functions/op answers containing tautological subexpressions or
/// constant branch conditions.
fn check_tautologies(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for rule in cx.declared_by_design::<kind::Rule>() {
        if RuleShape::tautology(rule).is_some()
            && let Some(at) = rule.at()
        {
            out.say((at, Subject::WHOLE), &Tautology::Rule { rule: rule.path() });
        }
    }
    for function in cx.declared_by_design::<kind::Fn>() {
        if Declared::<kind::CallableDecl>::from(function).has_tautological_subexpr()
            && let Some(at) = function.at()
        {
            out.say(
                (at, Subject::WHOLE),
                &Tautology::Callable {
                    callable: function.path(),
                },
            );
        }
    }
    for answer in cx.declared_by_design::<kind::Answer>() {
        if Declared::<kind::CallableDecl>::from(answer).has_tautological_subexpr()
            && let Some(at) = answer.at()
        {
            out.say(
                (at, Subject::WHOLE),
                &Tautology::Callable {
                    callable: answer.path(),
                },
            );
        }
    }
    for method in cx.declared_by_design::<kind::Method>() {
        if Declared::<kind::CallableDecl>::from(method).has_tautological_subexpr()
            && let Some(at) = method.at()
        {
            out.say(
                (at, Subject::WHOLE),
                &Tautology::Callable {
                    callable: method.path(),
                },
            );
        }
    }
}

/// Flags internal records carrying `etc` when not marked `via wire`, `via observed`, or `via world.below`.
fn check_open_records(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let wire_mark = cx.wire_mark();
    let observed_mark = cx.observed_mark();
    let below_mark = cx.roles().below_attr;
    for record in cx.declared_by_design::<kind::Record>() {
        if record.has_etc()
            && !record.carries(wire_mark)
            && !observed_mark.is_some_and(|mark| record.carries(mark))
            && !record.carries(below_mark)
            && let Some(at) = record.at()
        {
            out.say(
                (at, Subject::WHOLE),
                &OpenRecord {
                    record: record.path(),
                },
            );
        }
    }
}

/// Flags `?` hole constants that no non-tautological rule, transition, or function reads.
fn check_unused_holes(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let used = cx.used_consts_in_nontrivial_bodies();
    for konst in cx.declared_by_design::<kind::Const>() {
        if konst.has_hole()
            && !used.contains(&konst.id())
            && let Some(at) = konst.at()
        {
            out.say((at, Subject::WHOLE), &UnusedHole { hole: konst.path() });
        }
    }
}
