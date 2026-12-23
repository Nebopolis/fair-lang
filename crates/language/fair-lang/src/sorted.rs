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
        matches!(self, Class::Surface | Class::Private | Class::Design)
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
        self.statement == other.statement && self.class == other.class && self.names == other.names
    }
}

impl Sorted {
    /// The header of the columns its `Display` writes.
    pub const COLUMNS: &str = "id\tkind\tcondition\tstatement\tclass\tnames";
}

impl fmt::Display for Class {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Class::Surface => "surface",
            Class::Private => "private",
            Class::Design => "design",
            Class::Unresolved => "unresolved",
            Class::Undecided => "undecided",
        })
    }
}

impl fmt::Display for Standing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Standing::Carried => "carried",
            Standing::Helper => "helper",
            Standing::State => "state",
            Standing::Elsewhere => "elsewhere",
            Standing::Value => "value",
            Standing::World => "world",
        })
    }
}

impl fmt::Display for Sorted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}\t{}\t", self.statement, self.class)?;
        let mut groups: Vec<(Standing, Vec<&str>)> = Vec::new();
        for named in &self.names {
            match groups.last_mut() {
                Some((standing, paths)) if *standing == named.standing => paths.push(&named.path),
                _ => groups.push((named.standing, vec![&named.path])),
            }
        }
        let said: Vec<String> = (groups.iter())
            .map(|(standing, paths)| format!("{standing}: {}", paths.join(", ")))
            .collect();
        f.write_str(&said.join("; "))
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
        let nodes = self.tied_nodes();
        sorted
            .direct
            .iter()
            .copied()
            .flat_map(|key| std::iter::once(key).chain(self.keyed().ancestors(key)))
            .filter_map(|key| Some((key, nodes.get(&key)?.fingerprint)))
            .collect()
    }

    /// Each statement of `scope`'s set ([`Design::derived_obligations`]) with the declarations
    /// its term names and its class, by what the code of `scope` must carry; every node where
    /// `scope` is empty.
    #[must_use]
    pub fn sorted_statements(&self, scope: &BTreeSet<NodeKey>) -> Vec<Sorted> {
        self.sort(scope, None)
    }

    /// The statements and source rules of exactly these deliverable nodes, including any
    /// mixed rule that a design error keeps out of the compiled obligations.
    #[must_use]
    pub fn sort_deliverable(&self, nodes: &BTreeSet<NodeKey>) -> (Vec<Sorted>, RuleInventory) {
        let mut rules = RuleInventory::default();
        let statements = self.sort(nodes, Some(&mut rules));
        (statements, rules)
    }

    /// Each statement sorted by what its term reads. A deliverable's empty scope stays empty.
    fn sort(
        &self,
        scope: &BTreeSet<NodeKey>,
        inventory: Option<&mut RuleInventory>,
    ) -> Vec<Sorted> {
        if inventory.is_some() && scope.is_empty() {
            return Vec::new();
        }
        let set = self.statement_terms(scope, inventory);
        let code = ScopeCode::new(self, scope, &BTreeSet::new());
        let holders = Holders::of(set.iter().map(|(statement, _)| statement));
        let walked: Vec<Option<Walked>> = (set.iter())
            .map(|(statement, term)| {
                term.as_ref()
                    .map(|term| self.walk(&code, &holders, statement, term))
            })
            .collect();
        let used: BTreeSet<String> = (walked.iter().flatten())
            .filter(|walked| walked.reads_code)
            .flat_map(|walked| walked.reached.iter().cloned())
            .collect();
        (set.into_iter().zip(walked))
            .map(|((statement, _), walked)| {
                let Some(walked) = walked else {
                    return Sorted {
                        direct: statement
                            .key
                            .into_iter()
                            .flat_map(|key| self.uses().reads(key))
                            .collect(),
                        statement,
                        class: Class::Unresolved,
                        names: Vec::new(),
                    };
                };
                let private =
                    |standing: &Standing| matches!(standing, Standing::Helper | Standing::State);
                // A function the design computes is a private item where a statement that reads
                // the code uses it.
                let class = match &walked.of_helper {
                    _ if walked.of_std => Class::Undecided,
                    Some((helper, true)) if !walked.reads_code && !used.contains(helper) => {
                        Class::Design
                    }
                    Some(_) => Class::Private,
                    None if !walked.reads_code => Class::Design,
                    None if walked.names.values().any(private) => Class::Private,
                    None => Class::Surface,
                };
                let mut names: Vec<Named> = (walked.names.into_iter())
                    .map(|(path, standing)| Named { path, standing })
                    .collect();
                names.sort_by(|a, b| (a.standing, &a.path).cmp(&(b.standing, &b.path)));
                Sorted {
                    statement,
                    class,
                    names,
                    direct: walked.direct,
                }
            })
            .collect()
    }

    /// What `term` names and reads of `code`.
    fn walk(
        &self,
        code: &ScopeCode<'_>,
        holders: &Holders,
        statement: &DerivedObligation,
        term: &Term<'_>,
    ) -> Walked {
        let (of, read) = term_parts(term);
        let mut names = BTreeMap::new();
        let (mut types, mut ops) = (BTreeSet::new(), BTreeSet::new());
        let mut along = Along::written(&read.path);
        for &term in &read.terms {
            code.collect_term_deps(term, &mut types, &mut ops, &mut BTreeSet::new(), &mut along);
        }
        for &ty in &read.bound {
            code.collect_ty_deps(ty, &mut types, &mut BTreeSet::new());
        }
        let mut of_carried = false;
        let mut of_helper = None;
        let mut of_std = matches!(term, Term::Of(_) | Term::Transition(_));
        // Each state place it reads or primes is held by the code, unless the world gives it.
        let mut reads_state = false;
        for &decl in &of {
            if let Some((path, standing)) = self.named(code, decl) {
                of_std = false;
                of_carried |= standing == Standing::Carried;
                reads_state |= standing == Standing::State;
                if standing == Standing::Helper {
                    let computed = op_of(decl).is_some_and(|op| code.has_body(op));
                    of_helper = Some((path.clone(), computed));
                }
                names.insert(path, standing);
            }
        }
        for &op in &ops {
            names.extend(self.op_named(code, op));
        }
        names.extend(types.iter().filter_map(|&ty| self.type_named(code, ty)));
        for place in state_read(self.modelled(), &read.terms) {
            if let Some((path, standing)) = self.named(code, place) {
                let standing = match standing {
                    Standing::World => Standing::World,
                    _ => Standing::State,
                };
                reads_state |= standing == Standing::State;
                names.insert(path, standing);
            }
        }
        let reach = code.reach(&read.terms, &read.path, &read.bound, holders);
        // It reads the code's answer of each op whose answer the design leaves to the code.
        let left_to_code = reach.ops.iter().any(|&op| code.left_to_code(op));
        let reached_ops = reach.ops.iter().filter_map(|&op| self.op_named(code, op));
        let reached_types = (reach.types.iter()).filter_map(|&ty| self.type_named(code, ty));
        let direct_names = (names.iter()).map(|(path, standing)| (path.clone(), *standing));
        let reached = reached_ops
            .chain(reached_types)
            .chain(direct_names)
            .filter(|(_, standing)| *standing == Standing::Helper)
            .map(|(path, _)| path)
            .collect();
        // A split term's enclosing lines can name sibling arms. Take its signature separately.
        if !read.path.is_empty()
            && let Term::Op { op, .. } = term
            && let Some(body) = op
                .as_kind::<kind::CallableDecl>()
                .and_then(|decl| decl.sound())
        {
            for param in body.params() {
                code.collect_ty_deps(param.ty(), &mut types, &mut BTreeSet::new());
            }
            code.collect_ty_deps(body.root().ty(), &mut types, &mut BTreeSet::new());
        }
        let mut direct: BTreeSet<_> = ops
            .into_iter()
            .filter_map(|op| match op {
                OpDecl::Value(value) => Some(self.modelled().handle::<kind::Value>(value).any()),
                _ => code.declared(op),
            })
            .chain(types.into_iter().filter_map(|ty| code.type_declared(ty)))
            .chain(of)
            .chain(
                along
                    .places
                    .into_iter()
                    .map(|place| state_decl(self.modelled(), place)),
            )
            .filter_map(|decl| code.key_of(decl.at()))
            .collect();
        if let Some(key) = statement.key {
            if read.path.is_empty() {
                direct.extend(self.uses().reads(key));
            }
            direct.remove(&key);
        }
        Walked {
            names,
            direct,
            reads_code: !read.whatever
                && (of_carried || reads_state || left_to_code || reach.reached != Reached::Nothing),
            reached,
            of_helper,
            of_std,
        }
    }

    /// The path of the op `op` and what `code` has of it; none for one of std.
    fn op_named(&self, code: &ScopeCode<'_>, op: OpDecl) -> Option<(String, Standing)> {
        match code.declared(op) {
            Some(decl) => self.named(code, decl),
            None => Some((code.op_path(op), Standing::Value)),
        }
    }

    /// The path of the type `ty` and what `code` has of it; none for a union and one of std.
    fn type_named(&self, code: &ScopeCode<'_>, ty: TypeDecl) -> Option<(String, Standing)> {
        self.named(code, code.type_declared(ty)?)
    }

    /// The path of `decl` and what `code` has of it; none for one of std.
    fn named(&self, code: &ScopeCode<'_>, decl: Declared<'_, Any>) -> Option<(String, Standing)> {
        if decl.at().is_none_or(|at| at.file.is_std()) {
            return None;
        }
        // A variant is its enum's.
        let decl = match decl.as_kind::<kind::Variant>() {
            Some(variant) => variant.above()?,
            None => decl,
        };
        let standing = if decl_is_outside_code(self.modelled(), decl) {
            Standing::World
        } else if self.declaration_carried_in_code(decl) {
            if code.in_scope(decl.at()) {
                Standing::Carried
            } else {
                Standing::Elsewhere
            }
        } else if let Some(konst) = decl.as_kind::<kind::Const>()
            && (konst.sound()).is_some_and(|body| !left_open(body.root()))
        {
            Standing::Value
        } else if decl.as_kind::<kind::Var>().is_some() || decl.as_kind::<kind::Machine>().is_some()
        {
            Standing::State
        } else {
            Standing::Helper
        };
        Some((decl.path().to_string(), standing))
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
    let mut read = Read::default();
    let of = match term {
        Term::Op { op, region } => {
            read.terms.push(region.stated);
            read.path.clone_from(&region.steps);
            vec![*op]
        }
        Term::Rule {
            rule,
            premise,
            region,
        } => {
            read.bound = rule_params(*rule);
            read.terms.extend(*premise);
            read.terms.push(region.stated);
            read.path.clone_from(&region.steps);
            rule_of(*rule)
        }
        Term::MixedRule {
            rule,
            terms,
            inputs,
        } => {
            read.bound = rule_params(*rule);
            read.bound.extend(inputs);
            read.terms.clone_from(terms);
            rule_of(*rule)
        }
        // A side is a case of what states it, where its comparison holds or fails; one that
        // reads no input the design alone decides.
        Term::Side {
            comparison, within, ..
        } => {
            read.terms.push(*comparison);
            read.whatever = compares_itself(*comparison);
            if reads_no_input(*comparison) {
                return (Vec::new(), read);
            }
            match &*within.1 {
                Term::Rule {
                    rule,
                    premise,
                    region,
                } => {
                    read.terms.extend(*premise);
                    read.terms.push(region.stated);
                    read.bound = rule_params(*rule);
                    Vec::new()
                }
                Term::Op { op: of, .. } | Term::Predicate { of, .. } => vec![*of],
                _ => Vec::new(),
            }
        }
        Term::Predicate { of, holds, .. } => {
            read.terms.extend(holds.iter().map(|(_, held)| *held));
            vec![*of]
        }
        Term::Of(of) | Term::Transition(Transition { of, .. }) => of.clone(),
    };
    (of, read)
}

/// The op `decl` is, where it is a const, fn, method or answer.
fn op_of(decl: Declared<'_, Any>) -> Option<OpDecl> {
    if let Some(c) = decl.as_kind::<kind::Const>() {
        Some(OpDecl::Const(c.id()))
    } else if let Some(f) = decl.as_kind::<kind::Fn>() {
        Some(OpDecl::Fn(f.id()))
    } else if let Some(m) = decl.as_kind::<kind::Method>() {
        Some(OpDecl::Method(m.id()))
    } else {
        decl.as_kind::<kind::Answer>()
            .map(|a| OpDecl::Answer(a.id()))
    }
}

/// The declaration of each state place `terms` read or prime: a var, a machine's one instance,
/// or what a store holds.
fn state_read<'b>(model: &'b Modelled, terms: &[TermRef<'b>]) -> Vec<Declared<'b, Any>> {
    let mut places = Vec::new();
    let mut open: Vec<TermRef<'b>> = terms.to_vec();
    while let Some(term) = open.pop() {
        let form = term.form();
        let place = match &form {
            Form::Held(place) => Some(*place),
            Form::Primed(primed) => match primed.root {
                PlaceRoot::Held(place) => Some(place),
                PlaceRoot::Local(_) => None,
            },
            _ => None,
        };
        places.extend(place.map(|place| state_decl(model, place)));
        let parts: Vec<TermRef<'b>> = form.all_parts();
        open.extend(parts);
    }
    places
}

fn state_decl(model: &Modelled, place: StatePlace) -> Declared<'_, Any> {
    match place {
        StatePlace::Var(var) => model.handle::<kind::Var>(var).any(),
        StatePlace::Instance(machine) => model.handle::<kind::Machine>(machine).any(),
        StatePlace::Store(value) => model.handle::<kind::Value>(value).any(),
    }
}

/// A rule nested under an op states what it does, and one for a machine states what holds its state.
fn rule_of(rule: Declared<'_, kind::Rule>) -> Vec<Declared<'_, Any>> {
    (rule.above())
        .filter(|above| {
            above.as_kind::<kind::RoutineDecl>().is_some() || above.as_kind::<kind::Op>().is_some()
        })
        .into_iter()
        .chain(rule.machine().map(machine_state))
        .collect()
}

/// The types of the parameters of `rule`.
fn rule_params(rule: Declared<'_, kind::Rule>) -> Vec<TyId> {
    (rule.sound().into_iter())
        .flat_map(|parts| parts.params().iter().map(|p| p.ty()).collect::<Vec<_>>())
        .collect()
}
