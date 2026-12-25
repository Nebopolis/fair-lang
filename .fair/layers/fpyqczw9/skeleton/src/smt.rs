//! A question as a script an SMT solver reads: one table from the forms of
//! the questions to those of SMT-LIB, for every design. An operation the
//! table leaves out is a function nothing is said of, so what the solver
//! refutes is refuted, and a script says which it left open.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Digest, Word as _};

use crate::question::{
    Arm, Choice, Fact, Family, Function, LoopKind, Named, Over, Question, Questions, Sort, Term,
};

/// What a script asks of the question it is made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aim {
    /// Whether the claim can fail where all it is given holds.
    Fails,
    /// Whether the claim can hold with all it is given.
    Holds,
    /// Whether all it is given can hold.
    Given,
    /// Whether all it is given but the rules of its step's calls can.
    GivenBare,
}

/// A question as an SMT-LIB script.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Script {
    /// The script, which asks one `(check-sat)`.
    pub text: String,
    /// What it says nothing of: with any, a model it has may be none of the question.
    pub open: Vec<String>,
    /// The functions it reads that no body gives, of which its facts say all there is.
    pub free: Vec<String>,
}

/// A term as SMT-LIB writes it, with its sort.
#[derive(Clone, Debug)]
struct Said {
    text: String,
    sort: Sort,
}

/// What names and sorts stand for where a term is read.
#[derive(Clone, Default)]
struct Env {
    names: Vec<(String, Said)>,
    sorts: BTreeMap<String, Sort>,
}

impl Env {
    fn with(&self, name: &str, said: Said) -> Env {
        todo!()
    }

    fn get(&self, name: &str) -> Option<&Said> {
        todo!()
    }
}

/// What a loop ranges over, as its body reads it.
struct Ranged {
    /// The names around it, with those it binds.
    inner: Env,
    /// Each symbol it binds.
    binds: Vec<(String, Sort)>,
    /// What each is, to be a member.
    guards: Vec<String>,
    /// The collection, where it is over one.
    members: Option<Said>,
}

/// A family at its sorts: its constructors, and the families its parts read.
struct Data {
    arms: String,
    reads: BTreeSet<String>,
}

/// A function at its sorts, as a call reads it.
#[derive(Clone)]
struct Called {
    symbol: String,
    takes: Vec<Sort>,
    gives: Sort,
}

type Wrote<T> = Result<T, String>;

fn list(of: Sort) -> Sort {
    todo!()
}

fn set(of: Sort) -> Sort {
    todo!()
}

fn optional(of: Sort) -> Sort {
    todo!()
}

/// `name` as a symbol, each name its own: SMT-LIB quotes any text but its own
/// two marks, which a third one spells.
fn quoted(name: &str) -> String {
    todo!()
}

/// The greatest character the solver's texts hold.
const LAST_CHAR: char = '\u{2ffff}';

fn applied(of: &str, args: &[String]) -> String {
    todo!()
}

fn texts(args: &[Said]) -> Vec<String> {
    todo!()
}

/// `text` as a string literal, each character past plain ASCII by its number.
fn literal(text: &str) -> String {
    todo!()
}

/// The name of a sort with no sort left open.
fn label(sort: &Sort) -> String {
    todo!()
}

/// `sort` with what `with` gives in place of each sort it names.
fn at(sort: &Sort, with: &BTreeMap<String, Sort>) -> Sort {
    todo!()
}

/// What the sorts `names` stand for where `pattern` is `sort`, added to `found`.
fn matched(
    pattern: &Sort,
    sort: &Sort,
    names: &[String],
    found: &mut BTreeMap<String, Sort>,
) -> bool {
    todo!()
}

/// Whether `sort` names one of `names`.
fn names_any(sort: &Sort, names: &[String]) -> bool {
    todo!()
}

/// Hands `read` each term `term` is made of, itself first.
fn each_term<'t>(term: &'t Term, read: &mut dyn FnMut(&'t Term)) {
    todo!()
}

/// The names `term` binds.
fn bound_in(term: &Term) -> BTreeSet<&str> {
    todo!()
}

/// The operations of which a fact says something the solver does not know.
const SAID_BY_FACTS: [&str; 29] = [
    "mul",
    "div",
    "length",
    "under",
    "join_path",
    "parent",
    "base_name",
    "stem",
    "extension",
    "plain",
    "trim",
    "trim_end",
    "lines",
    "split_lines",
    "split_once",
    "words",
    "chars",
    "lower",
    "paragraphs",
    "parse_decimal",
    "flatten",
    "zip",
    "median",
    "values",
    "entries",
    "dedupe",
    "ordered_union",
    "abs",
    "keys",
];

impl Questions {
    /// The script that asks `aim` of `question`, one of these.
    ///
    /// # Errors
    /// Why a term of it has no sort the script can say.
    pub fn script(&self, question: &Question, aim: Aim) -> Result<Script, String> {
        todo!()
    }
}

struct Writer<'q> {
    families: BTreeMap<&'q str, &'q Family>,
    functions: BTreeMap<&'q str, &'q Function>,
    /// Each sort read, by its name.
    sorts: BTreeMap<String, Sort>,
    opaque: BTreeSet<String>,
    /// The values known by identity of each sort.
    atoms: BTreeMap<String, BTreeSet<String>>,
    data: BTreeMap<String, Data>,
    called: BTreeMap<String, Called>,
    /// The functions whose bodies are being written, the outermost first.
    under: Vec<String>,
    recursive: BTreeSet<String>,
    /// The line of each function with no body, by its symbol.
    declared: BTreeMap<String, String>,
    /// The line of each function with one, after those it calls.
    defined: Vec<String>,
    /// What holds.
    holds: Vec<String>,
    open: BTreeSet<String>,
    free: BTreeSet<String>,
    next: u32,
}

impl<'q> Writer<'q> {
    fn question(mut self, question: &'q Question, shared: &[&'q Fact], aim: Aim) -> Wrote<Script> {
        todo!()
    }

    /// Keeps a fact, or leaves it open where it is not said: with less
    /// given, what the solver refutes is refuted still.
    fn given(&mut self, fact: &Fact, said: Wrote<Said>) {
        todo!()
    }

    /// Gives each fact that is of any sort at the sorts the script reads,
    /// and at those it reads there, a few times over.
    fn at_each_sort(&mut self, facts: &[&'q Fact], env: &Env) {
        todo!()
    }

    /// Whether `fact`, which reads `read`, says something of what `heads`
    /// are. A law still to be shown says nothing the operations it reads do
    /// not hold, so it is of use where they are read. What is stated is of
    /// the functions no body gives, and binds every question where it is of
    /// none.
    fn says_of(&self, fact: &Fact, read: &BTreeSet<String>, heads: &BTreeSet<String>) -> bool {
        todo!()
    }

    /// What `term` reads that a fact may say something of: each function it
    /// calls, through the bodies of each, and each operation of the table's
    /// that no solver knows.
    fn heads(&self, term: &'q Term, found: &mut BTreeSet<String>) {
        todo!()
    }

    fn script(self) -> Script {
        todo!()
    }

    /// The declarations of the data, each after those its parts read, and
    /// those that read each other together.
    fn data_lines(&self) -> Vec<String> {
        todo!()
    }

    /// `sort`, with no sort left open, as SMT-LIB writes it.
    fn sort(&mut self, sort: &Sort) -> Wrote<String> {
        todo!()
    }

    /// Writes the family `family` at `args` once, under `name`.
    fn family(&mut self, name: &str, family: &str, args: &[Sort]) -> Wrote<()> {
        todo!()
    }

    /// The sort of each part of each arm of the family `family` at `args`.
    fn arms(&self, family: &str, args: &[Sort]) -> Wrote<Vec<Vec<Sort>>> {
        todo!()
    }

    fn fresh(&mut self, name: &str) -> String {
        todo!()
    }

    /// `said` where a value of `want` stands: an int is the ratio it is.
    fn fit(said: Said, want: &Sort) -> Wrote<Said> {
        todo!()
    }

    /// `term`, as a value of `want` where one is asked.
    fn term(&mut self, term: &'q Term, want: Option<&Sort>, env: &Env) -> Wrote<Said> {
        todo!()
    }

    fn read(&mut self, term: &'q Term, want: Option<&Sort>, env: &Env) -> Wrote<Said> {
        todo!()
    }

    fn part_sort(&self, of: &Sort, arm: &Arm, nth: usize) -> Wrote<Sort> {
        todo!()
    }

    fn make(&mut self, arm: &Arm, sort: Sort, args: &'q [Term], env: &Env) -> Wrote<Said> {
        todo!()
    }

    /// Each of `terms` once, at the sort they are asked at or else at their
    /// one sort, a ratio where some are ints and some ratios.
    fn at_one_sort(
        &mut self,
        terms: impl IntoIterator<Item = &'q Term>,
        want: Option<&Sort>,
        env: &Env,
    ) -> Wrote<(Vec<String>, Sort)> {
        todo!()
    }

    fn choose(
        &mut self,
        cases: &'q [Choice],
        covers: bool,
        want: Option<&Sort>,
        env: &Env,
    ) -> Wrote<Said> {
        todo!()
    }

    /// The function `of` at `sorts`, with its body where it has one the
    /// script can say.
    fn function(&mut self, of: &str, sorts: Vec<Sort>) -> Wrote<Called> {
        todo!()
    }

    /// The value of a form the script says nothing of but that it is the
    /// same wherever what it reads is.
    fn opened(&mut self, what: &str, read: &[&'q Term], gives: &Sort, env: &Env) -> Wrote<Said> {
        todo!()
    }

    /// A call of a function of `args` that nothing is said of.
    fn unsaid(&mut self, name: &str, args: &[Said], gives: &Sort) -> Wrote<Said> {
        todo!()
    }

    /// Two terms at the one sort of both, a ratio where one is.
    fn both(&mut self, a: &'q Term, b: &'q Term, env: &Env) -> Wrote<(Said, Said)> {
        todo!()
    }

    /// That `of`, of a collection, holds `one`.
    fn holds_member(of: &Said, one: &str) -> Wrote<String> {
        todo!()
    }

    fn member_sort(of: &Said) -> Wrote<Sort> {
        todo!()
    }

    /// The set each `y` for which `holds` says so is a member of.
    fn members_that(
        &mut self,
        of: &Sort,
        holds: impl FnOnce(&str) -> Wrote<String>,
    ) -> Wrote<Said> {
        todo!()
    }

    /// The names `vars` bind over `over`, each with what makes it a member.
    fn ranged(&mut self, vars: &'q [Named], over: &'q Over, env: &Env) -> Wrote<Ranged> {
        todo!()
    }

    fn a_loop(&mut self, term: &'q Term, want: Option<&Sort>, env: &Env) -> Wrote<Said> {
        todo!()
    }

    /// `of` as a set, where it is a list or a set.
    fn as_set(&mut self, of: Said) -> Wrote<Said> {
        todo!()
    }

    /// The list, the set or the map of `sort` that `args` write out.
    fn written_out(&mut self, sort: Sort, args: &'q [Term], env: &Env) -> Wrote<Said> {
        todo!()
    }

    /// That `a` comes before `b`, or is it too where `or_is`.
    fn ordered(&mut self, a: &'q Term, b: &'q Term, or_is: bool, env: &Env) -> Wrote<Said> {
        todo!()
    }

    /// How many a set holds: of which the script says what a set with one more holds.
    fn size(&mut self, of: &Said) -> Wrote<Said> {
        todo!()
    }

    /// An operation: here one on truths or that compares, else as the next
    /// kinds of them say.
    fn op(&mut self, op: &str, args: &'q [Term], want: Option<&Sort>, env: &Env) -> Wrote<Said> {
        todo!()
    }

    fn on_numbers(&mut self, op: &str, args: &'q [Term], env: &Env) -> Wrote<Said> {
        todo!()
    }

    /// An operation on texts, or else on collections.
    fn on_texts(
        &mut self,
        op: &str,
        args: &'q [Term],
        want: Option<&Sort>,
        env: &Env,
    ) -> Wrote<Said> {
        todo!()
    }

    /// An operation on sets or maps, or else on lists.
    fn on_collections(
        &mut self,
        op: &str,
        args: &'q [Term],
        want: Option<&Sort>,
        env: &Env,
    ) -> Wrote<Said> {
        todo!()
    }

    fn sets(&mut self, op: &str, a: &'q Term, b: &'q Term, env: &Env) -> Wrote<Said> {
        todo!()
    }

    /// The operations on lists, and those of which nothing is said.
    fn lists(&mut self, op: &str, args: &'q [Term], want: Option<&Sort>, env: &Env) -> Wrote<Said> {
        todo!()
    }

    /// The optional that holds `value`, of `of`, where `there` holds.
    fn some_where(&mut self, there: &str, value: &str, of: &Sort) -> Wrote<Said> {
        todo!()
    }
}

/// That `of`, of a family, is at its `nth` arm.
fn is_arm(of: &Said, nth: u32) -> String {
    todo!()
}

/// The names of the families `sort` reads, a map's held values as optionals.
fn data_in(sort: &Sort, found: &mut BTreeSet<String>) {
    todo!()
}

/// The sort an operation nothing is said of gives of `args`.
fn gives(op: &str, args: &[Said]) -> Option<Sort> {
    todo!()
}

/// The most sorts one fact is given at.
const MOST_INSTANCES: usize = 16;

/// What the sorts of `fact` may stand for among `sorts`.
fn instances(fact: &Fact, sorts: &[Sort]) -> Vec<BTreeMap<String, Sort>> {
    todo!()
}
