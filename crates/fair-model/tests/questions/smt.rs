//! A question as a script an SMT solver reads: one table from the forms of
//! the questions to those of SMT-LIB, for every design. An operation the
//! table leaves out is a function nothing is said of, so what the solver
//! refutes is refuted, and a script says which it left open.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Digest, Word as _};

use fair_core::question::{
    Arm, Choice, Fact, Family, Function, LoopKind, Named, Over, Question, Questions, Sort, Term,
};

/// What a script asks of the question it is made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Aim {
    /// Whether the claim can fail where all it is given holds.
    Fails,
    /// Whether the claim can hold with all it is given.
    Holds,
    /// Whether all it is given can hold.
    Given,
    /// Whether the claim can hold with all it is given but the rules of its
    /// step's calls.
    HoldsBare,
}

/// A question as an SMT-LIB script.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Script {
    /// The script, which asks one `(check-sat)`.
    pub(crate) text: String,
    /// What it says nothing of: with any, a model it has may be none of the question.
    pub(crate) open: Vec<String>,
    /// The functions it reads that no body gives, of which its facts say all there is.
    pub(crate) free: Vec<String>,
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
        let mut env = self.clone();
        env.names.push((name.to_owned(), said));
        env
    }

    fn get(&self, name: &str) -> Option<&Said> {
        let found = self.names.iter().rev().find(|(one, _)| one == name);
        found.map(|(_, said)| said)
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
    Sort::List { of: Box::new(of) }
}

fn set(of: Sort) -> Sort {
    Sort::Set { of: Box::new(of) }
}

fn optional(of: Sort) -> Sort {
    Sort::Data {
        family: "optional".to_owned(),
        args: vec![of],
    }
}

/// `name` as a symbol, each name its own: SMT-LIB quotes any text but its own
/// two marks, which a third one spells.
fn quoted(name: &str) -> String {
    let spelt = name.replace('^', "^c");
    let spelt = spelt.replace('|', "^b").replace('\\', "^s");
    format!("|{spelt}|")
}

/// The greatest character the solver's texts hold.
const LAST_CHAR: char = '\u{2ffff}';

fn applied(of: &str, args: &[String]) -> String {
    if args.is_empty() {
        of.to_owned()
    } else {
        format!("({of} {})", args.join(" "))
    }
}

fn texts(args: &[Said]) -> Vec<String> {
    args.iter().map(|arg| arg.text.clone()).collect()
}

/// `text` as a string literal, each character past plain ASCII by its number.
fn literal(text: &str) -> String {
    let mut out = String::from("\"");
    for one in text.chars() {
        match one {
            '"' => out.push_str("\"\""),
            '\\' => out.push_str("\\u{5c}"),
            ' '..='~' => out.push(one),
            _ => {
                let number = format!("\\u{{{:x}}}", u32::from(one));
                out.push_str(&number);
            }
        }
    }
    out.push('"');
    out
}

/// The name of a sort with no sort left open.
fn label(sort: &Sort) -> String {
    match sort {
        Sort::Truth => "truth".to_owned(),
        Sort::Int => "int".to_owned(),
        Sort::Ratio => "ratio".to_owned(),
        Sort::Text => "text".to_owned(),
        Sort::List { of } => format!("list[{}]", label(of)),
        Sort::Set { of } => format!("set[{}]", label(of)),
        Sort::Map { key, held } => format!("map[{}, {}]", label(key), label(held)),
        Sort::Data { family, args } if args.is_empty() => family.clone(),
        Sort::Data { family, args } => {
            let args: Vec<String> = args.iter().map(label).collect();
            format!("{family}[{}]", args.join(", "))
        }
        Sort::Opaque { name } => name.clone(),
    }
}

/// `sort` with what `with` gives in place of each sort it names.
fn at(sort: &Sort, with: &BTreeMap<String, Sort>) -> Sort {
    match sort {
        Sort::Truth | Sort::Int | Sort::Ratio | Sort::Text => sort.clone(),
        Sort::List { of } => list(at(of, with)),
        Sort::Set { of } => set(at(of, with)),
        Sort::Map { key, held } => Sort::Map {
            key: Box::new(at(key, with)),
            held: Box::new(at(held, with)),
        },
        Sort::Data { family, args } => Sort::Data {
            family: family.clone(),
            args: args.iter().map(|arg| at(arg, with)).collect(),
        },
        Sort::Opaque { name } => with.get(name).cloned().unwrap_or_else(|| sort.clone()),
    }
}

/// What the sorts `names` stand for where `pattern` is `sort`, added to `found`.
fn matched(
    pattern: &Sort,
    sort: &Sort,
    names: &[String],
    found: &mut BTreeMap<String, Sort>,
) -> bool {
    match (pattern, sort) {
        (Sort::Opaque { name }, _) if names.contains(name) => {
            found.entry(name.clone()).or_insert_with(|| sort.clone()) == sort
        }
        (Sort::List { of: a }, Sort::List { of: b })
        | (Sort::Set { of: a }, Sort::Set { of: b }) => matched(a, b, names, found),
        (Sort::Map { key: a, held: x }, Sort::Map { key: b, held: y }) => {
            matched(a, b, names, found) && matched(x, y, names, found)
        }
        (Sort::Data { family: a, args: x }, Sort::Data { family: b, args: y }) => {
            a == b
                && x.len() == y.len()
                && (x.iter().zip(y)).all(|(one, other)| matched(one, other, names, found))
        }
        _ => pattern == sort,
    }
}

/// Whether `sort` names one of `names`.
fn names_any(sort: &Sort, names: &[String]) -> bool {
    match sort {
        Sort::Truth | Sort::Int | Sort::Ratio | Sort::Text => false,
        Sort::List { of } | Sort::Set { of } => names_any(of, names),
        Sort::Map { key, held } => names_any(key, names) || names_any(held, names),
        Sort::Data { args, .. } => args.iter().any(|arg| names_any(arg, names)),
        Sort::Opaque { name } => names.contains(name),
    }
}

/// Hands `read` each term `term` is made of, itself first.
fn each_term<'t>(term: &'t Term, read: &mut dyn FnMut(&'t Term)) {
    read(term);
    let mut all = |terms: &'t [Term]| terms.iter().for_each(|one| each_term(one, read));
    match term {
        Term::Truth { .. }
        | Term::Num { .. }
        | Term::Text { .. }
        | Term::Atom { .. }
        | Term::Var { .. } => {}
        Term::Op { args, .. }
        | Term::Written { args, .. }
        | Term::Make { args, .. }
        | Term::Call { args, .. } => all(args),
        Term::Part { of, .. } | Term::Is { of, .. } => all(std::slice::from_ref(of)),
        Term::Choose { cases, .. } => {
            for Choice { when, then } in cases {
                all(std::slice::from_ref(when));
                all(std::slice::from_ref(then));
            }
        }
        Term::Loop {
            over, when, then, ..
        } => {
            match over {
                Over::Members { of } => all(std::slice::from_ref(of)),
                Over::Values { holds, .. } => all(std::slice::from_ref(holds)),
                Over::Range { low, high } => {
                    all(std::slice::from_ref(low));
                    all(std::slice::from_ref(high));
                }
            }
            all(when);
            all(then);
        }
        Term::Let { value, then, .. } => {
            all(std::slice::from_ref(value));
            all(std::slice::from_ref(then));
        }
    }
}

/// The names `term` binds.
fn bound_in(term: &Term) -> BTreeSet<&str> {
    let mut found = BTreeSet::new();
    each_term(term, &mut |one| match one {
        Term::Loop { vars, over, .. } => {
            found.extend(vars.iter().map(|var| var.name.as_str()));
            if let Over::Values { value, .. } = over {
                found.insert(value.name.as_str());
            }
        }
        Term::Let { name, .. } => {
            found.insert(name.as_str());
        }
        _ => {}
    });
    found
}

/// The operations of which a fact says something the solver does not know.
const SAID_BY_FACTS: [&str; 30] = [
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
    "split",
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

/// The script that asks `aim` of `question`, one of these.
///
/// # Errors
/// Why a term of it has no sort the script can say.
pub(crate) fn script(
    questions: &Questions,
    question: &Question,
    aim: Aim,
) -> Result<Script, String> {
    let shared: Vec<&Fact> = (questions.facts.iter())
        .filter(|one| question.shares.contains(&one.name))
        .map(|one| &one.fact)
        .collect();
    let functions =
        (questions.functions.iter().chain(&question.functions)).map(|one| (one.name.as_str(), one));
    let families = questions
        .families
        .iter()
        .map(|one| (one.name.as_str(), one));
    let writer = Writer {
        families: families.collect(),
        functions: functions.collect(),
        sorts: BTreeMap::new(),
        opaque: BTreeSet::new(),
        atoms: BTreeMap::new(),
        data: BTreeMap::new(),
        called: BTreeMap::new(),
        under: Vec::new(),
        recursive: BTreeSet::new(),
        declared: BTreeMap::new(),
        defined: Vec::new(),
        holds: Vec::new(),
        open: BTreeSet::new(),
        free: BTreeSet::new(),
        next: 0,
    };
    writer.question(question, &shared, aim)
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
        let mut env = Env::default();
        for value in &question.values {
            let sort = value.sort.clone();
            let symbol = quoted(&value.name);
            let sort_text = self.sort(&sort)?;
            let line = format!("(declare-const {symbol} {sort_text})");
            self.declared.insert(symbol.clone(), line);
            let text = symbol;
            env.names.push((value.name.clone(), Said { text, sort }));
        }
        self.open.extend(question.lacks.iter().cloned());
        let mut heads = BTreeSet::new();
        self.heads(&question.claim, &mut heads);
        let mut facts: Vec<&'q Fact> = Vec::new();
        for fact in &question.given {
            if aim == Aim::HoldsBare && fact.of_call {
                continue;
            }
            self.heads(&fact.holds, &mut heads);
            facts.push(fact);
        }
        // A shared fact is given where it says something of what the rest reads.
        let mut left: Vec<&'q Fact> = shared.to_vec();
        loop {
            let before = left.len();
            let mut rest = Vec::new();
            for fact in left {
                let mut read = BTreeSet::new();
                self.heads(&fact.holds, &mut read);
                if self.says_of(fact, &read, &heads) {
                    heads.extend(read);
                    facts.push(fact);
                } else {
                    rest.push(fact);
                }
            }
            left = rest;
            if left.len() == before {
                break;
            }
        }
        let claim = self.term(&question.claim, Some(&Sort::Truth), &env)?.text;
        match aim {
            Aim::Fails => self.holds.push(format!("(not {claim})")),
            Aim::Holds | Aim::HoldsBare => self.holds.push(claim),
            Aim::Given => {}
        }
        for fact in facts.iter().filter(|fact| fact.sorts.is_empty()) {
            let said = self.term(&fact.holds, Some(&Sort::Truth), &env);
            self.given(fact, said);
        }
        let every: Vec<&'q Fact> = (facts.into_iter())
            .filter(|fact| !fact.sorts.is_empty())
            .collect();
        self.at_each_sort(&every, &env);
        Ok(self.script())
    }

    /// Keeps a fact, or leaves it open where it is not said: with less
    /// given, what the solver refutes is refuted still.
    fn given(&mut self, fact: &Fact, said: Wrote<Said>) {
        match said {
            Ok(said) => self.holds.push(said.text),
            Err(why) => {
                self.open.insert(format!("the fact {}: {why}", fact.from));
            }
        }
    }

    /// Gives each fact that is of any sort at the sorts the script reads,
    /// and at those it reads there, a few times over.
    fn at_each_sort(&mut self, facts: &[&'q Fact], env: &Env) {
        const ROUNDS: usize = 3;
        let mut done: BTreeSet<(usize, String)> = BTreeSet::new();
        for round in 0..=ROUNDS {
            let sorts: Vec<Sort> = self.sorts.values().cloned().collect();
            for (nth, fact) in facts.iter().enumerate() {
                for (at, with) in instances(fact, &sorts).into_iter().enumerate() {
                    let key = format!("{with:?}");
                    if !done.insert((nth, key)) {
                        continue;
                    }
                    if round == ROUNDS || at >= MOST_INSTANCES {
                        // A law still to be shown says nothing a model could break.
                        if fact.footing != "owed" {
                            let from = &fact.from;
                            self.open.insert(format!("the fact {from} at each sort"));
                        }
                        continue;
                    }
                    let mut env = env.clone();
                    env.sorts = with;
                    let said = self.term(&fact.holds, Some(&Sort::Truth), &env);
                    self.given(fact, said);
                }
            }
        }
    }

    /// Whether `fact`, which reads `read`, says something of what `heads`
    /// are. A law still to be shown says nothing the operations it reads do
    /// not hold, so it is of use where they are read. What is stated is of
    /// the functions no body gives, and binds every question where it is of
    /// none.
    fn says_of(&self, fact: &Fact, read: &BTreeSet<String>, heads: &BTreeSet<String>) -> bool {
        if fact.footing == "owed" {
            return !read.is_disjoint(heads);
        }
        let bodiless = |of: &&String| {
            let function = self.functions.get(of.as_str());
            function.is_some_and(|function| function.is.is_empty())
        };
        let mut of = read.iter().filter(bodiless).peekable();
        of.peek().is_none() || of.any(|of| heads.contains(of))
    }

    /// What `term` reads that a fact may say something of: each function it
    /// calls, through the bodies of each, and each operation of the table's
    /// that no solver knows.
    fn heads(&self, term: &'q Term, found: &mut BTreeSet<String>) {
        let mut calls: Vec<&'q str> = Vec::new();
        each_term(term, &mut |one| match one {
            Term::Op { op, .. } if SAID_BY_FACTS.contains(&op.as_str()) => {
                found.insert(format!("op {op}"));
            }
            Term::Call { of, .. } => calls.push(of),
            _ => {}
        });
        for of in calls {
            if found.insert(of.to_owned())
                && let Some(body) = self.functions.get(of).and_then(|f| f.is.first())
            {
                self.heads(body, found);
            }
        }
    }

    fn script(self) -> Script {
        let mut lines = vec!["(set-logic ALL)".to_owned()];
        for name in &self.opaque {
            lines.push(format!("(declare-sort {} 0)", quoted(name)));
        }
        lines.extend(self.data_lines());
        for (sort, ids) in &self.atoms {
            let each: Vec<String> = ids
                .iter()
                .map(|id| quoted(&format!("{sort}: {id}")))
                .collect();
            for one in &each {
                lines.push(format!("(declare-const {one} {})", quoted(sort)));
            }
            if each.len() > 1 {
                lines.push(format!("(assert (distinct {}))", each.join(" ")));
            }
        }
        lines.extend(self.declared.into_values());
        lines.extend(self.defined);
        lines.extend(self.holds.iter().map(|one| format!("(assert {one})")));
        lines.push("(check-sat)\n".to_owned());
        Script {
            text: lines.join("\n"),
            open: self.open.into_iter().collect(),
            free: self.free.into_iter().collect(),
        }
    }

    /// The declarations of the data, each after those its parts read, and
    /// those that read each other together.
    fn data_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        let mut done: BTreeSet<&str> = BTreeSet::new();
        while done.len() < self.data.len() {
            let reached = |from: &str| {
                let mut found: BTreeSet<&str> = BTreeSet::new();
                let mut work = vec![from];
                while let Some(one) = work.pop() {
                    if let Some((name, data)) = self.data.get_key_value(one)
                        && !done.contains(name.as_str())
                        && found.insert(name)
                    {
                        work.extend(data.reads.iter().map(String::as_str));
                    }
                }
                found
            };
            let left = self
                .data
                .keys()
                .filter(|name| !done.contains(name.as_str()));
            let Some(group) = left.map(|name| reached(name)).min_by_key(BTreeSet::len) else {
                break;
            };
            let names: Vec<String> = (group.iter())
                .map(|name| format!("({} 0)", quoted(name)))
                .collect();
            let arms: Vec<&str> = (group.iter())
                .filter_map(|name| Some(self.data.get(*name)?.arms.as_str()))
                .collect();
            lines.push(format!(
                "(declare-datatypes ({}) ({}))",
                names.join(" "),
                arms.join(" ")
            ));
            done.extend(group);
        }
        lines
    }

    /// `sort`, with no sort left open, as SMT-LIB writes it.
    fn sort(&mut self, sort: &Sort) -> Wrote<String> {
        self.sorts
            .entry(label(sort))
            .or_insert_with(|| sort.clone());
        Ok(match sort {
            Sort::Truth => "Bool".to_owned(),
            Sort::Int => "Int".to_owned(),
            Sort::Ratio => "Real".to_owned(),
            Sort::Text => "String".to_owned(),
            Sort::List { of } => format!("(Seq {})", self.sort(of)?),
            Sort::Set { of } => format!("(Array {} Bool)", self.sort(of)?),
            Sort::Map { key, held } => {
                let held = optional((**held).clone());
                format!("(Array {} {})", self.sort(key)?, self.sort(&held)?)
            }
            Sort::Data { family, args } => {
                let name = label(sort);
                if !self.data.contains_key(&name) {
                    self.family(&name, family, args)?;
                }
                quoted(&name)
            }
            Sort::Opaque { name } => {
                self.opaque.insert(name.clone());
                quoted(name)
            }
        })
    }

    /// Writes the family `family` at `args` once, under `name`.
    fn family(&mut self, name: &str, family: &str, args: &[Sort]) -> Wrote<()> {
        let arms = self.arms(family, args)?;
        self.data.insert(
            name.to_owned(),
            Data {
                arms: String::new(),
                reads: BTreeSet::new(),
            },
        );
        let mut reads = BTreeSet::new();
        let mut each = Vec::with_capacity(arms.len());
        for (nth, parts) in arms.iter().enumerate() {
            let mut fields = Vec::with_capacity(parts.len());
            for (place, part) in parts.iter().enumerate() {
                let field = quoted(&format!("{name}:{nth}.{place}"));
                fields.push(format!("({field} {})", self.sort(part)?));
                data_in(part, &mut reads);
            }
            each.push(format!(
                "({})",
                [vec![quoted(&format!("{name}:{nth}"))], fields]
                    .concat()
                    .join(" ")
            ));
        }
        let arms = format!("({})", each.join(" "));
        self.data.insert(name.to_owned(), Data { arms, reads });
        Ok(())
    }

    /// The sort of each part of each arm of the family `family` at `args`.
    fn arms(&self, family: &str, args: &[Sort]) -> Wrote<Vec<Vec<Sort>>> {
        let Some(found) = self.families.get(family) else {
            return match (family, args) {
                ("optional", [of]) => Ok(vec![Vec::new(), vec![of.clone()]]),
                ("tuple of 2", [_, _]) => Ok(vec![args.to_vec()]),
                _ => Err(format!("no family is {family}")),
            };
        };
        let with: BTreeMap<String, Sort> = (args.iter().enumerate())
            .map(|(nth, arg)| (format!("parameter {nth}"), arg.clone()))
            .collect();
        let parts = |parts: &[Named]| parts.iter().map(|part| at(&part.sort, &with)).collect();
        Ok(found.arms.iter().map(|arm| parts(&arm.parts)).collect())
    }

    fn fresh(&mut self, name: &str) -> String {
        self.next += 1;
        quoted(&format!("{name}!{}", self.next))
    }

    /// `said` where a value of `want` stands: an int is the ratio it is.
    fn fit(said: Said, want: &Sort) -> Wrote<Said> {
        if said.sort == *want {
            return Ok(said);
        }
        if (&said.sort, want) == (&Sort::Int, &Sort::Ratio) {
            return Ok(Said {
                text: format!("(to_real {})", said.text),
                sort: Sort::Ratio,
            });
        }
        Err(format!(
            "a value of {} stands where one of {} is asked",
            label(&said.sort),
            label(want)
        ))
    }

    /// `term`, as a value of `want` where one is asked.
    fn term(&mut self, term: &'q Term, want: Option<&Sort>, env: &Env) -> Wrote<Said> {
        let said = self.read(term, want, env)?;
        match want {
            Some(want) => Self::fit(said, want),
            None => Ok(said),
        }
    }

    fn read(&mut self, term: &'q Term, want: Option<&Sort>, env: &Env) -> Wrote<Said> {
        let said = |text: String, sort: Sort| Ok(Said { text, sort });
        match term {
            Term::Truth { v } => said(v.to_string(), Sort::Truth),
            Term::Num { v } => {
                let (minus, digits) = v
                    .strip_prefix('-')
                    .map_or((false, v.as_str()), |v| (true, v));
                let signed = |text: String| if minus { format!("(- {text})") } else { text };
                match digits.split_once('/') {
                    Some((n, d)) => said(signed(format!("(/ {n}.0 {d}.0)")), Sort::Ratio),
                    None => said(signed(digits.to_owned()), Sort::Int),
                }
            }
            Term::Text { v } if v.chars().any(|one| one > LAST_CHAR) => {
                self.open.insert(format!("the text {v:?}"));
                self.unsaid(&format!("the text {v:?}"), &[], &Sort::Text)
            }
            Term::Text { v } => said(literal(v), Sort::Text),
            Term::Atom { of, id } => {
                let sort = Sort::Opaque { name: of.clone() };
                self.sort(&sort)?;
                self.atoms.entry(of.clone()).or_default().insert(id.clone());
                said(quoted(&format!("{of}: {id}")), sort)
            }
            Term::Var { name } => {
                let found = env.get(name).cloned();
                found.ok_or_else(|| format!("nothing says what {name} is"))
            }
            Term::Op { op, args } => self.op(op, args, want, env),
            Term::Written { sort, args } => self.written_out(at(sort, &env.sorts), args, env),
            Term::Make { arm, sort, args } => self.make(arm, at(sort, &env.sorts), args, env),
            Term::Part { arm, nth, of, .. } => {
                let of = self.term(of, None, env)?;
                let part = self.part_sort(&of.sort, arm, *nth)?;
                let name = label(&of.sort);
                let field = quoted(&format!("{name}:{}.{nth}", arm.nth));
                said(format!("({field} {})", of.text), part)
            }
            Term::Is { arm, of } => {
                let of = self.term(of, None, env)?;
                self.sort(&of.sort)?;
                said(is_arm(&of, arm.nth), Sort::Truth)
            }
            Term::Choose { cases, covers } => self.choose(cases, *covers, want, env),
            Term::Call { of, sorts, args } => {
                let sorts = sorts.iter().map(|sort| at(sort, &env.sorts)).collect();
                let of = self.function(of, sorts)?;
                let mut each = Vec::with_capacity(args.len());
                for (arg, sort) in args.iter().zip(&of.takes) {
                    each.push(self.term(arg, Some(sort), env)?.text);
                }
                said(applied(&of.symbol, &each), of.gives)
            }
            Term::Loop { .. } => self.a_loop(term, want, env),
            Term::Let { name, value, then } => {
                let value = self.term(value, None, env)?;
                let symbol = self.fresh(name);
                let named = Said {
                    text: symbol.clone(),
                    sort: value.sort,
                };
                let then = self.term(then, want, &env.with(name, named))?;
                said(
                    format!("(let (({symbol} {})) {})", value.text, then.text),
                    then.sort,
                )
            }
        }
    }

    fn part_sort(&self, of: &Sort, arm: &Arm, nth: usize) -> Wrote<Sort> {
        let Sort::Data { family, args } = of else {
            return Err(format!("a part is read of a value of {}", label(of)));
        };
        let arms = self.arms(family, args)?;
        let parts = usize::try_from(arm.nth).ok().and_then(|at| arms.get(at));
        let part = parts.and_then(|parts| parts.get(nth)).cloned();
        part.ok_or_else(|| format!("{family} has no such part"))
    }

    fn make(&mut self, arm: &Arm, sort: Sort, args: &'q [Term], env: &Env) -> Wrote<Said> {
        self.sort(&sort)?;
        let mut each = Vec::with_capacity(args.len());
        for (nth, arg) in args.iter().enumerate() {
            let part = self.part_sort(&sort, arm, nth)?;
            each.push(self.term(arg, Some(&part), env)?.text);
        }
        let name = label(&sort);
        let text = applied(&quoted(&format!("{name}:{}", arm.nth)), &each);
        Ok(Said { text, sort })
    }

    /// Each of `terms` once, at the sort they are asked at or else at their
    /// one sort, a ratio where some are ints and some ratios.
    fn at_one_sort(
        &mut self,
        terms: impl IntoIterator<Item = &'q Term>,
        want: Option<&Sort>,
        env: &Env,
    ) -> Wrote<(Vec<String>, Sort)> {
        let each = terms.into_iter().map(|term| self.term(term, want, env));
        let each: Vec<Said> = each.collect::<Wrote<_>>()?;
        let ratio = each.iter().find(|said| said.sort == Sort::Ratio);
        let of = ratio.or_else(|| each.first()).map(|said| &said.sort);
        let sort = (want.or(of).cloned()).ok_or("nothing says the sort of a value")?;
        let texts = (each.into_iter()).map(|said| Ok(Self::fit(said, &sort)?.text));
        Ok((texts.collect::<Wrote<_>>()?, sort))
    }

    fn choose(
        &mut self,
        cases: &'q [Choice],
        covers: bool,
        want: Option<&Sort>,
        env: &Env,
    ) -> Wrote<Said> {
        let each = cases.iter().map(|case| &case.then);
        let (each, sort) = self.at_one_sort(each, want, env)?;
        let mut text = if covers {
            None
        } else {
            let read: Vec<&'q Term> = cases
                .iter()
                .flat_map(|one| [&one.when, &one.then])
                .collect();
            Some(self.opened("no case taken", &read, &sort, env)?.text)
        };
        for (Choice { when, .. }, then) in cases.iter().zip(each).rev() {
            text = Some(match text {
                None => then,
                Some(rest) => {
                    let when = self.term(when, Some(&Sort::Truth), env)?.text;
                    format!("(ite {when} {then} {rest})")
                }
            });
        }
        let text = text.ok_or("a choice has no case")?;
        Ok(Said { text, sort })
    }

    /// The function `of` at `sorts`, with its body where it has one the
    /// script can say.
    fn function(&mut self, of: &str, sorts: Vec<Sort>) -> Wrote<Called> {
        let Some(function) = self.functions.get(of).copied() else {
            return Err(format!("no function is {of}"));
        };
        let labels: Vec<String> = sorts.iter().map(label).collect();
        let name = if labels.is_empty() {
            of.to_owned()
        } else {
            format!("{of}[{}]", labels.join(", "))
        };
        if let Some(known) = self.called.get(&name) {
            if let Some(from) = self.under.iter().position(|one| *one == name) {
                self.recursive.extend(self.under.iter().skip(from).cloned());
            }
            return Ok(known.clone());
        }
        let mut env = Env {
            names: Vec::new(),
            sorts: function.sorts.iter().cloned().zip(sorts).collect(),
        };
        let mut takes = Vec::with_capacity(function.takes.len());
        let mut params = Vec::with_capacity(function.takes.len());
        for param in &function.takes {
            let sort = at(&param.sort, &env.sorts);
            let text = self.fresh(&param.name);
            params.push(format!("({text} {})", self.sort(&sort)?));
            let named = Said {
                text,
                sort: sort.clone(),
            };
            env.names.push((param.name.clone(), named));
            takes.push(sort);
        }
        let gives = at(&function.gives, &env.sorts);
        let gives_text = self.sort(&gives)?;
        let symbol = quoted(&name);
        let made = Called {
            symbol: symbol.clone(),
            takes,
            gives: gives.clone(),
        };
        self.called.insert(name.clone(), made.clone());
        self.under.push(name.clone());
        let body = (function.is.first())
            .map(|body| self.term(body, Some(&gives), &env).map(|body| body.text));
        self.under.pop();
        let recursive = self.recursive.contains(&name);
        match body.transpose() {
            // Of one with no body the facts it is read in say all there is.
            Ok(None) => {
                self.free.insert(of.to_owned());
            }
            Ok(Some(body)) if !recursive => {
                let params = params.join(" ");
                let line = format!("(define-fun {symbol} ({params}) {gives_text} {body})");
                self.defined.push(line);
                return Ok(made);
            }
            Ok(Some(body)) => {
                let args: Vec<String> = env
                    .names
                    .iter()
                    .map(|(_, said)| said.text.clone())
                    .collect();
                let call = applied(&symbol, &args);
                self.holds.push(if params.is_empty() {
                    format!("(= {call} {body})")
                } else {
                    let params = params.join(" ");
                    format!("(forall ({params}) (! (= {call} {body}) :pattern ({call})))")
                });
            }
            Err(why) => {
                self.open.insert(format!("{of}: {why}"));
            }
        }
        let takes: Wrote<Vec<String>> = made.takes.iter().map(|sort| self.sort(sort)).collect();
        let line = format!("(declare-fun {symbol} ({}) {gives_text})", takes?.join(" "));
        self.declared.insert(symbol, line);
        Ok(made)
    }

    /// The value of a form the script says nothing of but that it is the
    /// same wherever what it reads is.
    fn opened(&mut self, what: &str, read: &[&'q Term], gives: &Sort, env: &Env) -> Wrote<Said> {
        self.open.insert(what.to_owned());
        let mut free: Vec<&'q str> = Vec::new();
        let mut binds = BTreeSet::new();
        for term in read {
            binds.extend(bound_in(term));
            each_term(term, &mut |one| {
                if let Term::Var { name } = one
                    && env.get(name).is_some()
                    && !free.contains(&name.as_str())
                {
                    free.push(name);
                }
            });
        }
        // The same form over other names is the same function, where no name is bound in it too.
        let mut form = format!("{read:?}");
        if !free.iter().any(|name| binds.contains(name)) {
            for (nth, name) in free.iter().enumerate() {
                form = form.replace(
                    &format!("Var {{ name: {name:?} }}"),
                    &format!("Free {nth} "),
                );
            }
        }
        let form = Digest::of(format!("{form} {:?}", env.sorts).as_bytes());
        let form = form.word();
        let args: Vec<Said> = free
            .iter()
            .filter_map(|name| env.get(name).cloned())
            .collect();
        self.unsaid(&format!("{what} {form}"), &args, gives)
    }

    /// A call of a function of `args` that nothing is said of.
    fn unsaid(&mut self, name: &str, args: &[Said], gives: &Sort) -> Wrote<Said> {
        let labels: Vec<String> = args.iter().map(|arg| label(&arg.sort)).collect();
        let symbol = quoted(&format!("{name}[{}] {}", labels.join(", "), label(gives)));
        if !self.declared.contains_key(&symbol) {
            let mut takes = Vec::with_capacity(args.len());
            for arg in args {
                takes.push(self.sort(&arg.sort)?);
            }
            let gives = self.sort(gives)?;
            let line = format!("(declare-fun {symbol} ({}) {gives})", takes.join(" "));
            self.declared.insert(symbol.clone(), line);
        }
        Ok(Said {
            text: applied(&symbol, &texts(args)),
            sort: gives.clone(),
        })
    }

    /// Two terms at the one sort of both, a ratio where one is.
    fn both(&mut self, a: &'q Term, b: &'q Term, env: &Env) -> Wrote<(Said, Said)> {
        let (left, right) = (self.term(a, None, env)?, self.term(b, None, env)?);
        let sort = if right.sort == Sort::Ratio {
            Sort::Ratio
        } else {
            left.sort.clone()
        };
        Ok((Self::fit(left, &sort)?, Self::fit(right, &sort)?))
    }

    /// That `of`, of a collection, holds `one`.
    fn holds_member(of: &Said, one: &str) -> Wrote<String> {
        match of.sort {
            Sort::List { .. } => Ok(format!("(seq.contains {} (seq.unit {one}))", of.text)),
            Sort::Set { .. } => Ok(format!("(select {} {one})", of.text)),
            _ => Err(format!("{} has no members", label(&of.sort))),
        }
    }

    fn member_sort(of: &Said) -> Wrote<Sort> {
        match &of.sort {
            Sort::List { of } | Sort::Set { of } => Ok((**of).clone()),
            _ => Err(format!("{} has no members", label(&of.sort))),
        }
    }

    /// The set each `y` for which `holds` says so is a member of.
    fn members_that(
        &mut self,
        of: &Sort,
        holds: impl FnOnce(&str) -> Wrote<String>,
    ) -> Wrote<Said> {
        let (y, sort) = (self.fresh("y"), self.sort(of)?);
        Ok(Said {
            text: format!("(lambda (({y} {sort})) {})", holds(&y)?),
            sort: set(of.clone()),
        })
    }

    /// The names `vars` bind over `over`, each with what makes it a member.
    fn ranged(&mut self, vars: &'q [Named], over: &'q Over, env: &Env) -> Wrote<Ranged> {
        let mut inner = env.clone();
        let mut binds: Vec<(String, Sort)> = Vec::new();
        let mut guards: Vec<String> = Vec::new();
        let mut members: Option<Said> = None;
        match over {
            Over::Members { of } => {
                let of = self.term(of, None, env)?;
                let sort = Self::member_sort(&of)?;
                for var in vars {
                    let by_place = matches!(of.sort, Sort::List { .. });
                    let name = self.fresh(&var.name);
                    let text = if by_place {
                        guards.push(format!("(<= 0 {name})"));
                        guards.push(format!("(< {name} (seq.len {}))", of.text));
                        binds.push((name.clone(), Sort::Int));
                        format!("(seq.nth {} {name})", of.text)
                    } else {
                        guards.push(Self::holds_member(&of, &name)?);
                        binds.push((name.clone(), sort.clone()));
                        name
                    };
                    let sort = sort.clone();
                    inner.names.push((var.name.clone(), Said { text, sort }));
                }
                members = Some(of);
            }
            Over::Values { value, holds } => {
                for var in vars {
                    let sort = at(&var.sort, &env.sorts);
                    let text = self.fresh(&var.name);
                    binds.push((text.clone(), sort.clone()));
                    let named = Said { text, sort };
                    let met = self.term(
                        holds,
                        Some(&Sort::Truth),
                        &env.with(&value.name, named.clone()),
                    )?;
                    guards.push(met.text);
                    inner.names.push((var.name.clone(), named));
                }
            }
            Over::Range { low, high } => {
                let low = self.term(low, Some(&Sort::Ratio), env)?.text;
                let high = self.term(high, Some(&Sort::Ratio), env)?.text;
                for var in vars {
                    let text = self.fresh(&var.name);
                    guards.push(format!("(<= {low} (to_real {text}) {high})"));
                    binds.push((text.clone(), Sort::Int));
                    let sort = Sort::Int;
                    inner.names.push((var.name.clone(), Said { text, sort }));
                }
            }
        }
        Ok(Ranged {
            inner,
            binds,
            guards,
            members,
        })
    }

    fn a_loop(&mut self, term: &'q Term, want: Option<&Sort>, env: &Env) -> Wrote<Said> {
        let Term::Loop {
            what,
            vars,
            over,
            when,
            then,
            ..
        } = term
        else {
            return Err("a loop is asked for".to_owned());
        };
        let then_of = then.first();
        let Ranged {
            inner,
            binds,
            mut guards,
            members,
        } = self.ranged(vars, over, env)?;
        for one in when {
            guards.push(self.term(one, Some(&Sort::Truth), &inner)?.text);
        }
        guards.retain(|one| one != "true");
        let mut quantified = Vec::with_capacity(binds.len());
        for (name, sort) in &binds {
            quantified.push(format!("({name} {})", self.sort(sort)?));
        }
        let quantified = quantified.join(" ");
        let every = |mut all: Vec<String>, last: String, join: &str| match (join, all.len()) {
            (_, 0) => last,
            ("and", _) => {
                all.push(last);
                format!("(and {})", all.join(" "))
            }
            (_, 1) => format!("(=> {} {last})", all[0]),
            _ => format!("(=> (and {}) {last})", all.join(" ")),
        };
        match (what, then_of) {
            (LoopKind::Every | LoopKind::Some, Some(then)) => {
                let then = self.term(then, Some(&Sort::Truth), &inner)?.text;
                let text = if *what == LoopKind::Every {
                    format!("(forall ({quantified}) {})", every(guards, then, "=>"))
                } else {
                    format!("(exists ({quantified}) {})", every(guards, then, "and"))
                };
                Ok(Said {
                    text,
                    sort: Sort::Truth,
                })
            }
            (LoopKind::Set, Some(then)) => {
                let of = match want {
                    Some(Sort::Set { of }) => Some(&**of),
                    _ => None,
                };
                let then = self.term(then, of, &inner)?;
                let of = then.sort.clone();
                self.members_that(&of, |y| {
                    let is = format!("(= {y} {})", then.text);
                    Ok(format!(
                        "(exists ({quantified}) {})",
                        every(guards, is, "and")
                    ))
                })
            }
            _ => {
                let sort = match (what, want) {
                    (LoopKind::Count, _) => Sort::Int,
                    (_, Some(want)) => want.clone(),
                    (LoopKind::List, None) => list(self.at_one_sort(then, None, &inner)?.1),
                    (LoopKind::First | LoopKind::Last, None) => {
                        let members = members.ok_or("a member is picked of no collection")?;
                        Self::member_sort(&members)?
                    }
                    (_, None) => self.at_one_sort(then, None, &inner)?.1,
                };
                self.opened(&format!("the loop {what:?}"), &[term], &sort, env)
            }
        }
    }

    /// `of` as a set, where it is a list or a set.
    fn as_set(&mut self, of: Said) -> Wrote<Said> {
        if matches!(of.sort, Sort::Set { .. }) {
            return Ok(of);
        }
        let member = Self::member_sort(&of)?;
        self.members_that(&member, |y| Self::holds_member(&of, y))
    }

    /// The list, the set or the map of `sort` that `args` write out.
    fn written_out(&mut self, sort: Sort, args: &'q [Term], env: &Env) -> Wrote<Said> {
        let sort_text = self.sort(&sort)?;
        let text = match &sort {
            Sort::Map { key, held } => {
                let some = label(&optional((**held).clone()));
                let mut text = format!("((as const {sort_text}) {})", quoted(&format!("{some}:0")));
                for [at, held_there] in args.as_chunks::<2>().0 {
                    let at = self.term(at, Some(key), env)?.text;
                    let held = self.term(held_there, Some(held), env)?.text;
                    let held = format!("({} {held})", quoted(&format!("{some}:1")));
                    text = format!("(store {text} {at} {held})");
                }
                text
            }
            Sort::Set { of } => {
                let mut text = format!("((as const {sort_text}) false)");
                for one in args {
                    let one = self.term(one, Some(of), env)?.text;
                    text = format!("(store {text} {one} true)");
                }
                text
            }
            Sort::List { of } => {
                let mut units = Vec::with_capacity(args.len());
                for one in args {
                    units.push(format!(
                        "(seq.unit {})",
                        self.term(one, Some(of), env)?.text
                    ));
                }
                match &units[..] {
                    [] => format!("(as seq.empty {sort_text})"),
                    [one] => one.clone(),
                    _ => format!("(seq.++ {})", units.join(" ")),
                }
            }
            _ => return Err(format!("{} is written out", label(&sort))),
        };
        Ok(Said { text, sort })
    }

    /// That `a` comes before `b`, or is it too where `or_is`.
    fn ordered(&mut self, a: &'q Term, b: &'q Term, or_is: bool, env: &Env) -> Wrote<Said> {
        let (a, b) = self.both(a, b, env)?;
        let text = match (&a.sort, or_is) {
            (Sort::Int | Sort::Ratio, true) => format!("(<= {} {})", a.text, b.text),
            (Sort::Int | Sort::Ratio, false) => format!("(< {} {})", a.text, b.text),
            (Sort::Text, true) => format!("(str.<= {} {})", a.text, b.text),
            (Sort::Text, false) => format!("(str.< {} {})", a.text, b.text),
            (Sort::Truth, true) => format!("(=> {} {})", a.text, b.text),
            (Sort::Truth, false) => format!("(and (not {}) {})", a.text, b.text),
            (Sort::Data { family, args }, _)
                if self.arms(family, args)?.iter().all(Vec::is_empty) =>
            {
                let count = u32::try_from(self.arms(family, args)?.len()).unwrap_or(u32::MAX);
                self.sort(&a.sort)?;
                let place = |of: &Said| {
                    let last = count.saturating_sub(1);
                    (0..last).rev().fold(last.to_string(), |rest, nth| {
                        format!("(ite {} {nth} {rest})", is_arm(of, nth))
                    })
                };
                let by = if or_is { "<=" } else { "<" };
                format!("({by} {} {})", place(&a), place(&b))
            }
            _ => {
                self.open.insert("the order of values".to_owned());
                let name = if or_is { "at most" } else { "before" };
                return self.unsaid(name, &[a, b], &Sort::Truth);
            }
        };
        Ok(Said {
            text,
            sort: Sort::Truth,
        })
    }

    /// How many a set holds: of which the script says what a set with one more holds.
    fn size(&mut self, of: &Said) -> Wrote<Said> {
        self.open.insert("the size of a set".to_owned());
        let member = Self::member_sort(of)?;
        let name = format!("size of {}", label(&of.sort));
        let new = !self.called.contains_key(&name);
        let size = self.unsaid("size", std::slice::from_ref(of), &Sort::Int)?;
        if new {
            let symbol = quoted(&format!("size[{}] int", label(&of.sort)));
            let made = Called {
                symbol: symbol.clone(),
                takes: vec![of.sort.clone()],
                gives: Sort::Int,
            };
            self.called.insert(name, made);
            let (sort, one) = (self.sort(&of.sort)?, self.sort(&member)?);
            self.holds
                .push(format!("(= ({symbol} ((as const {sort}) false)) 0)"));
            self.holds.push(format!(
                "(forall ((s {sort})) (! (and (<= 0 ({symbol} s)) (=> (= ({symbol} s) 0) (= s ((as const {sort}) false)))) :pattern (({symbol} s))))"
            ));
            self.holds.push(format!(
                "(forall ((s {sort}) (x {one})) (! (= ({symbol} (store s x true)) (+ ({symbol} s) (ite (select s x) 0 1))) :pattern (({symbol} (store s x true)))))"
            ));
        }
        Ok(size)
    }

    /// An operation: here one on truths or that compares, else as the next
    /// kinds of them say.
    fn op(&mut self, op: &str, args: &'q [Term], want: Option<&Sort>, env: &Env) -> Wrote<Said> {
        let said = |text: String, sort: Sort| Ok(Said { text, sort });
        match (op, args) {
            ("not", [a]) => {
                let a = self.term(a, Some(&Sort::Truth), env)?.text;
                said(format!("(not {a})"), Sort::Truth)
            }
            ("and" | "or" | "implies" | "iff", [a, b]) => {
                let a = self.term(a, Some(&Sort::Truth), env)?.text;
                let b = self.term(b, Some(&Sort::Truth), env)?.text;
                let by = match op {
                    "implies" => "=>",
                    "iff" => "=",
                    _ => op,
                };
                said(format!("({by} {a} {b})"), Sort::Truth)
            }
            ("eq", [a, b]) => {
                let (a, b) = self.both(a, b, env)?;
                said(format!("(= {} {})", a.text, b.text), Sort::Truth)
            }
            ("lt" | "le", [a, b]) => self.ordered(a, b, op == "le", env),
            ("add" | "sub" | "mul" | "div" | "neg" | "abs" | "whole_part", _) => {
                self.on_numbers(op, args, env)
            }
            _ => self.on_texts(op, args, want, env),
        }
    }

    fn on_numbers(&mut self, op: &str, args: &'q [Term], env: &Env) -> Wrote<Said> {
        let said = |text: String, sort: Sort| Ok(Said { text, sort });
        match (op, args) {
            ("add" | "sub" | "mul", [a, b]) => {
                let (a, b) = self.both(a, b, env)?;
                let by = match op {
                    "add" => "+",
                    "sub" => "-",
                    _ => "*",
                };
                said(format!("({by} {} {})", a.text, b.text), a.sort)
            }
            ("div", [a, b]) => {
                // A quotient by zero has no value, where the solver gives it any.
                if !matches!(b, Term::Num { v } if v != "0") {
                    self.open
                        .insert("a quotient by what may be zero".to_owned());
                }
                let a = self.term(a, Some(&Sort::Ratio), env)?.text;
                let b = self.term(b, Some(&Sort::Ratio), env)?.text;
                said(format!("(/ {a} {b})"), Sort::Ratio)
            }
            ("neg", [a]) => {
                let a = self.term(a, None, env)?;
                said(format!("(- {})", a.text), a.sort)
            }
            ("abs", [a]) => {
                let a = self.term(a, None, env)?;
                let text = &a.text;
                said(
                    format!("(ite (< {text} 0) (- {text}) {text})"),
                    a.sort.clone(),
                )
            }
            ("whole_part", [a]) => {
                let a = self.term(a, Some(&Sort::Ratio), env)?.text;
                said(format!("(to_int {a})"), Sort::Int)
            }
            _ => Err(format!("{op} takes other operands")),
        }
    }

    /// An operation on texts, or else on collections.
    fn on_texts(
        &mut self,
        op: &str,
        args: &'q [Term],
        want: Option<&Sort>,
        env: &Env,
    ) -> Wrote<Said> {
        let said = |text: String, sort: Sort| Ok(Said { text, sort });
        let int = &Sort::Int;
        match (op, args) {
            // The length is asked of a text or a collection, an arm of their sum.
            ("length", [Term::Make { args, .. }]) if args.len() == 1 => {
                self.op(op, args, want, env)
            }
            ("length", [a]) => {
                let a = self.term(a, None, env)?;
                match a.sort {
                    Sort::Text => said(format!("(str.len {})", a.text), Sort::Int),
                    Sort::List { .. } => said(format!("(seq.len {})", a.text), Sort::Int),
                    Sort::Set { .. } => self.size(&a),
                    _ => Err(format!("the length of {} is asked", label(&a.sort))),
                }
            }
            ("concat", [a, b]) => {
                let (a, b) = match want {
                    Some(want) => (
                        self.term(a, Some(want), env)?,
                        self.term(b, Some(want), env)?,
                    ),
                    None => self.both(a, b, env)?,
                };
                let by = if a.sort == Sort::Text { "str" } else { "seq" };
                said(format!("({by}.++ {} {})", a.text, b.text), a.sort)
            }
            ("starts_with" | "ends_with" | "contains", [a, b]) => {
                let a = self.term(a, Some(&Sort::Text), env)?.text;
                let b = self.term(b, Some(&Sort::Text), env)?.text;
                said(
                    match op {
                        "starts_with" => format!("(str.prefixof {b} {a})"),
                        "ends_with" => format!("(str.suffixof {b} {a})"),
                        _ => format!("(str.contains {a} {b})"),
                    },
                    Sort::Truth,
                )
            }
            ("absolute", [a]) => {
                let a = self.term(a, Some(&Sort::Text), env)?.text;
                said(format!("(str.prefixof \"/\" {a})"), Sort::Truth)
            }
            ("path_text", [a]) => self.term(a, Some(&Sort::Text), env),
            ("decimal", [a]) => {
                let a = self.term(a, Some(int), env)?.text;
                let text = format!(
                    "(ite (<= 0 {a}) (str.from_int {a}) (str.++ \"-\" (str.from_int (- {a}))))"
                );
                said(text, Sort::Text)
            }
            ("head", [a, n]) => {
                let a = self.term(a, Some(&Sort::Text), env)?.text;
                let n = self.term(n, Some(int), env)?.text;
                said(format!("(str.substr {a} 0 {n})"), Sort::Text)
            }
            ("tail", [a, n]) => {
                let a = self.term(a, Some(&Sort::Text), env)?.text;
                let n = self.term(n, Some(int), env)?.text;
                let text = format!(
                    "(ite (<= (str.len {a}) {n}) {a} (str.substr {a} (- (str.len {a}) {n}) {n}))"
                );
                said(text, Sort::Text)
            }
            _ => self.on_collections(op, args, want, env),
        }
    }

    /// An operation on sets or maps, or else on lists.
    fn on_collections(
        &mut self,
        op: &str,
        args: &'q [Term],
        want: Option<&Sort>,
        env: &Env,
    ) -> Wrote<Said> {
        let said = |text: String, sort: Sort| Ok(Said { text, sort });
        match (op, args) {
            ("member", [v, of]) => {
                let of = self.term(of, None, env)?;
                let member = Self::member_sort(&of)?;
                let v = self.term(v, Some(&member), env)?.text;
                said(Self::holds_member(&of, &v)?, Sort::Truth)
            }
            ("union" | "inter" | "without" | "subset", [a, b]) => self.sets(op, a, b, env),
            ("set_of", [a]) => {
                let of = match want {
                    Some(Sort::Set { of }) => Some(list((**of).clone())),
                    _ => None,
                };
                let a = self.term(a, of.as_ref(), env)?;
                self.as_set(a)
            }
            ("union_all", [a]) => {
                let a = self.term(a, None, env)?;
                let one = Self::member_sort(&a)?;
                let s = self.fresh("s");
                let held = Said {
                    text: s.clone(),
                    sort: one.clone(),
                };
                let (member, sort) = (Self::member_sort(&held)?, self.sort(&one)?);
                self.members_that(&member, |y| {
                    let (among, holds) =
                        (Self::holds_member(&a, &s)?, Self::holds_member(&held, y)?);
                    Ok(format!("(exists (({s} {sort})) (and {among} {holds}))"))
                })
            }
            ("range", [low, high]) => {
                let low = self.term(low, Some(&Sort::Ratio), env)?.text;
                let high = self.term(high, Some(&Sort::Ratio), env)?.text;
                self.members_that(&Sort::Int, |y| {
                    Ok(format!("(<= {low} (to_real {y}) {high})"))
                })
            }
            ("lookup", [map, key]) => {
                let map = self.term(map, None, env)?;
                let Sort::Map { key: of, held } = &map.sort else {
                    return Err(format!("a key is looked up in {}", label(&map.sort)));
                };
                let key = self.term(key, Some(of), env)?.text;
                said(
                    format!("(select {} {key})", map.text),
                    optional((**held).clone()),
                )
            }
            ("keys", [map]) => {
                let map = self.term(map, None, env)?;
                let Sort::Map { key, held } = &map.sort else {
                    return Err(format!("the keys of {} are asked", label(&map.sort)));
                };
                let held = optional((**held).clone());
                self.sort(&held)?;
                self.members_that(key, |y| {
                    let at = Said {
                        text: format!("(select {} {y})", map.text),
                        sort: held,
                    };
                    Ok(is_arm(&at, 1))
                })
            }
            _ => self.lists(op, args, want, env),
        }
    }

    fn sets(&mut self, op: &str, a: &'q Term, b: &'q Term, env: &Env) -> Wrote<Said> {
        let (a, b) = (self.term(a, None, env)?, self.term(b, None, env)?);
        let (a, b) = (self.as_set(a)?, self.as_set(b)?);
        if a.sort != b.sort {
            return Err(format!(
                "{} is joined with {}",
                label(&a.sort),
                label(&b.sort)
            ));
        }
        let member = Self::member_sort(&a)?;
        if op == "subset" {
            let (y, sort) = (self.fresh("y"), self.sort(&member)?);
            return Ok(Said {
                text: format!(
                    "(forall (({y} {sort})) (=> (select {} {y}) (select {} {y})))",
                    a.text, b.text
                ),
                sort: Sort::Truth,
            });
        }
        self.members_that(&member, |y| {
            let (a, b) = (
                format!("(select {} {y})", a.text),
                format!("(select {} {y})", b.text),
            );
            Ok(match op {
                "union" => format!("(or {a} {b})"),
                "inter" => format!("(and {a} {b})"),
                _ => format!("(and {a} (not {b}))"),
            })
        })
    }

    /// The operations on lists, and those of which nothing is said.
    fn lists(&mut self, op: &str, args: &'q [Term], want: Option<&Sort>, env: &Env) -> Wrote<Said> {
        let first_want = match op {
            "take" | "drop" | "insert_at" | "replace_at" | "dedupe" | "ordered_union" => want,
            _ => None,
        };
        let mut each = Vec::with_capacity(args.len());
        for (nth, arg) in args.iter().enumerate() {
            let list_of = each.first().map(|first: &Said| first.sort.clone());
            let arg_want = match (op, nth, list_of) {
                (_, 0, _) => first_want.cloned(),
                ("index", 1, Some(Sort::List { of }))
                | ("insert_at" | "replace_at", 2, Some(Sort::List { of })) => Some(*of),
                ("ordered_union", 1, of) => of,
                _ => None,
            };
            each.push(self.term(arg, arg_want.as_ref(), env)?);
        }
        let of = each
            .first()
            .map(|first| (first.text.clone(), first.sort.clone()));
        let rest: Vec<String> = each.iter().skip(1).map(|one| one.text.clone()).collect();
        if let Some((l, sort)) = of
            && let Sort::List { of } = &sort
        {
            let same = |text: String| {
                Ok(Said {
                    text,
                    sort: sort.clone(),
                })
            };
            let take = |n: &str| format!("(seq.extract {l} 0 {n})");
            // A place before the first is the first, where the solver has no element.
            let drop = |n: &str| {
                format!("(ite (<= {n} 0) {l} (seq.extract {l} {n} (- (seq.len {l}) {n})))")
            };
            match (op, &rest[..]) {
                ("take", [n]) => return same(take(n)),
                ("drop", [n]) => return same(drop(n)),
                ("insert_at", [n, v]) => {
                    return same(format!("(seq.++ {} (seq.unit {v}) {})", take(n), drop(n)));
                }
                ("replace_at", [n, v]) => {
                    let after = drop(&format!("(+ {n} 1)"));
                    return same(format!(
                        "(ite (and (<= 0 {n}) (< {n} (seq.len {l}))) (seq.++ {} (seq.unit {v}) {after}) {l})",
                        take(n)
                    ));
                }
                ("first", []) => {
                    return self.some_where(
                        &format!("(< 0 (seq.len {l}))"),
                        &format!("(seq.nth {l} 0)"),
                        of,
                    );
                }
                ("nth", [n]) => {
                    let there = format!("(and (<= 0 {n}) (< {n} (seq.len {l})))");
                    return self.some_where(&there, &format!("(seq.nth {l} {n})"), of);
                }
                ("index", [x]) => {
                    let at = format!("(seq.indexof {l} (seq.unit {x}) 0)");
                    return self.some_where(&format!("(<= 0 {at})"), &at, &Sort::Int);
                }
                _ => {}
            }
        }
        let gives = gives(op, &each).or_else(|| want.cloned());
        let gives = gives.ok_or_else(|| format!("nothing says what {op} gives"))?;
        self.open.insert(op.to_owned());
        self.unsaid(op, &each, &gives)
    }

    /// The optional that holds `value`, of `of`, where `there` holds.
    fn some_where(&mut self, there: &str, value: &str, of: &Sort) -> Wrote<Said> {
        let sort = optional(of.clone());
        self.sort(&sort)?;
        let name = label(&sort);
        let (none, some) = (quoted(&format!("{name}:0")), quoted(&format!("{name}:1")));
        Ok(Said {
            text: format!("(ite {there} ({some} {value}) {none})"),
            sort,
        })
    }
}

/// That `of`, of a family, is at its `nth` arm.
fn is_arm(of: &Said, nth: u32) -> String {
    let arm = quoted(&format!("{}:{nth}", label(&of.sort)));
    format!("((_ is {arm}) {})", of.text)
}

/// The names of the families `sort` reads, a map's held values as optionals.
fn data_in(sort: &Sort, found: &mut BTreeSet<String>) {
    match sort {
        Sort::Truth | Sort::Int | Sort::Ratio | Sort::Text | Sort::Opaque { .. } => {}
        Sort::List { of } | Sort::Set { of } => data_in(of, found),
        Sort::Map { key, held } => {
            data_in(key, found);
            data_in(&optional((**held).clone()), found);
        }
        Sort::Data { .. } => {
            found.insert(label(sort));
        }
    }
}

/// The sort an operation nothing is said of gives of `args`.
fn gives(op: &str, args: &[Said]) -> Option<Sort> {
    let first = args.first().map(|first| &first.sort);
    Some(match (op, first) {
        (
            "trim" | "trim_end" | "lower" | "parent" | "extension" | "base_name" | "stem"
            | "join_path",
            _,
        ) => Sort::Text,
        ("lines", _) => Sort::Int,
        ("split" | "split_lines" | "paragraphs" | "words" | "chars", _) => list(Sort::Text),
        ("under" | "plain", _) => Sort::Truth,
        ("parse_decimal", _) => optional(Sort::Ratio),
        ("split_once", _) => optional(Sort::Data {
            family: "tuple of 2".to_owned(),
            args: vec![Sort::Text, Sort::Text],
        }),
        ("flatten", Some(Sort::List { of })) => (**of).clone(),
        ("median", Some(Sort::List { of })) => optional((**of).clone()),
        ("dedupe" | "ordered_union", Some(of)) => of.clone(),
        ("values", Some(Sort::Map { held, .. })) => list((**held).clone()),
        _ => return None,
    })
}

/// The most sorts one fact is given at.
const MOST_INSTANCES: usize = 16;

/// What the sorts of `fact` may stand for among `sorts`.
fn instances(fact: &Fact, sorts: &[Sort]) -> Vec<BTreeMap<String, Sort>> {
    let mut patterns: Vec<&Sort> = Vec::new();
    each_term(&fact.holds, &mut |one| match one {
        Term::Loop { vars, .. } => patterns.extend(vars.iter().map(|var| &var.sort)),
        Term::Call { sorts, .. } => patterns.extend(sorts),
        _ => {}
    });
    patterns.retain(|sort| names_any(sort, &fact.sorts));
    let mut all: Vec<BTreeMap<String, Sort>> = vec![BTreeMap::new()];
    // Each pattern that reads a sort still open says what it may stand for.
    for pattern in patterns {
        let mut next = Vec::new();
        for with in &all {
            let open = fact.sorts.iter().any(|name| {
                !with.contains_key(name) && names_any(pattern, std::slice::from_ref(name))
            });
            if !open {
                next.push(with.clone());
                continue;
            }
            for sort in sorts {
                let mut found = with.clone();
                if matched(pattern, sort, &fact.sorts, &mut found) && !next.contains(&found) {
                    next.push(found);
                }
            }
        }
        // One more than are given says that some are left out.
        next.truncate(MOST_INSTANCES + 1);
        all = next;
    }
    all.retain(|with| fact.sorts.iter().all(|name| with.contains_key(name)));
    all
}
