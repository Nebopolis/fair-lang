//! Each statement of a scope's set with the declarations its term names and its class, read from
//! the design and what the scope's code must carry, with no compile.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fair_base::{NodeKey, Parts as _, ShortHash};
use fair_names::symbols::forms::StatePlace;
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_terms::{Form, PlaceRoot, TermRef};
use fair_types::kind::TyId;
use serde::Serialize;

use crate::obligations::{Step, Term, Transition, decl_is_outside_code, machine_state};
use crate::reach::{
    Along, Holders, OpDecl, Reached, ScopeCode, TypeDecl, compares_itself, left_open,
    reads_no_input,
};
use crate::{DerivedObligation, Design, RuleInventory};

/// What a statement is about, by what a scope's code must carry of what it reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    /// It reads the scope's code, and it names no helper and no state.
    Surface,
    /// It reads the scope's code and names a helper only the design defines or state the code
    /// holds; or it is a statement of such state or of a helper, unless that helper is a function
    /// the design computes that no statement which reads the code uses.
    Private,
    /// It reads nothing the scope's code carries, so the design check holds it.
    Design,
    /// Its term does not resolve, so it is not sorted.
    Unresolved,
    /// It states no term and is of no declaration the design places outside std, so the walk
    /// cannot tell which code it is about.
    Undecided,
}

impl Class {
    /// Whether the walk sorted the statement into one of the three classes.
    #[must_use]
    pub fn sorted(self) -> bool {
        todo!()
    }
}

/// What the code of a scope has of a declaration a statement names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// The scope's code must carry it.
    Carried,
    /// Only the design defines it: a fn, method, answer, record or enum no code must carry, or a
    /// const no code must carry whose value the design leaves open.
    Helper,
    /// State the code holds and no item at its surface shows: a var, a machine's one instance,
    /// or what a store holds.
    State,
    /// The code of another scope must carry it.
    Elsewhere,
    /// A value the design gives: a const no code must carry whose value it fixes, or a declared
    /// value.
    Value,
    /// The world gives it: it is `via observed`, `via law` or `via world.below`.
    World,
}

/// A declaration a statement names, with what the scope's code has of it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Named {
    /// Its path.
    pub path: String,
    /// What the scope's code has of it.
    pub standing: Standing,
}

/// One statement of a scope's set with the declarations its term names and its class.
#[derive(Clone, Debug, Eq, Serialize)]
pub struct Sorted {
    /// The statement.
    #[serde(flatten)]
    pub statement: DerivedObligation,
    /// Its class.
    pub class: Class,
    /// Each declaration its term names, by its standing and then its path: what it states of,
    /// and what its terms compute, test and range over, less std's.
    pub names: Vec<Named>,
    /// The keys behind a statement's reads, compared separately across revisions.
    #[serde(skip)]
    direct: BTreeSet<NodeKey>,
}

impl PartialEq for Sorted {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Sorted {
    /// The header of the columns its `Display` writes.
    pub const COLUMNS: &str = "id\tkind\tcondition\tstatement\tclass\tnames";
}

impl fmt::Display for Class {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl fmt::Display for Standing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl fmt::Display for Sorted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// What one statement's term names and reads of the scope's code, before its class.
struct Walked {
    names: BTreeMap<String, Standing>,
    direct: BTreeSet<NodeKey>,
    /// Whether it reads the scope's code. A comparison of a term with itself reads nothing.
    reads_code: bool,
    /// The helpers it reaches through every body, by their paths.
    reached: BTreeSet<String>,
    /// The path of the helper it is a statement of, where it is one, and whether the design
    /// computes that helper by its body.
    of_helper: Option<(String, bool)>,
    /// It states no term and is of no declaration the design places outside std.
    of_std: bool,
}

impl Design {
    /// The stable keys and fingerprints of this statement's direct reads and their ancestors.
    #[must_use]
    pub fn statement_dependencies(&self, sorted: &Sorted) -> BTreeMap<NodeKey, ShortHash> {
        todo!()
    }

    /// Each statement of `scope`'s set ([`Design::derived_obligations`]) with the declarations
    /// its term names and its class, by what the code of `scope` must carry; every node where
    /// `scope` is empty.
    #[must_use]
    pub fn sorted_statements(&self, scope: &BTreeSet<NodeKey>) -> Vec<Sorted> {
        todo!()
    }

    /// The statements and source rules of exactly these deliverable nodes, including any
    /// mixed rule that a design error keeps out of the compiled obligations.
    #[must_use]
    pub fn sort_deliverable(&self, nodes: &BTreeSet<NodeKey>) -> (Vec<Sorted>, RuleInventory) {
        todo!()
    }

    /// Each statement sorted by what its term reads. A deliverable's empty scope stays empty.
    fn sort(
        &self,
        scope: &BTreeSet<NodeKey>,
        inventory: Option<&mut RuleInventory>,
    ) -> Vec<Sorted> {
        todo!()
    }

    /// What `term` names and reads of `code`.
    fn walk(
        &self,
        code: &ScopeCode<'_>,
        holders: &Holders,
        statement: &DerivedObligation,
        term: &Term<'_>,
    ) -> Walked {
        todo!()
    }

    /// The path of the op `op` and what `code` has of it; none for one of std.
    fn op_named(&self, code: &ScopeCode<'_>, op: OpDecl) -> Option<(String, Standing)> {
        todo!()
    }

    /// The path of the type `ty` and what `code` has of it; none for a union and one of std.
    fn type_named(&self, code: &ScopeCode<'_>, ty: TypeDecl) -> Option<(String, Standing)> {
        todo!()
    }

    /// The path of `decl` and what `code` has of it; none for one of std.
    fn named(&self, code: &ScopeCode<'_>, decl: Declared<'_, Any>) -> Option<(String, Standing)> {
        todo!()
    }
}

/// What a statement's term reads: its terms, along the arm its path takes of each match, and the
/// types of the parameters it ranges over.
#[derive(Default)]
struct Read<'b> {
    terms: Vec<TermRef<'b>>,
    path: Vec<Step<'b>>,
    bound: Vec<TyId>,
    /// It compares a term with itself, so it holds or fails whatever the code does.
    whatever: bool,
}

/// What `term` is of, and what it reads.
fn term_parts<'b>(term: &Term<'b>) -> (Vec<Declared<'b, Any>>, Read<'b>) {
    todo!()
}

/// The op `decl` is, where it is a const, fn, method or answer.
fn op_of(decl: Declared<'_, Any>) -> Option<OpDecl> {
    todo!()
}

/// The declaration of each state place `terms` read or prime: a var, a machine's one instance,
/// or what a store holds.
fn state_read<'b>(model: &'b Modelled, terms: &[TermRef<'b>]) -> Vec<Declared<'b, Any>> {
    todo!()
}

fn state_decl(model: &Modelled, place: StatePlace) -> Declared<'_, Any> {
    todo!()
}

/// A rule nested under an op states what it does, and one for a machine states what holds its state.
fn rule_of(rule: Declared<'_, kind::Rule>) -> Vec<Declared<'_, Any>> {
    todo!()
}

/// The types of the parameters of `rule`.
fn rule_params(rule: Declared<'_, kind::Rule>) -> Vec<TyId> {
    todo!()
}
