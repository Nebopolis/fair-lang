//! What std states of a function with no proof holds of what the check computes
//! for it: each contract of a function a native gives, and each rule under one,
//! is computed at many inputs from the text its module ships.

#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeSet;
use std::fmt::Write as _;

use fair_interp::eval::Eval;
use fair_sema::model::declared::kind;
use fair_value::EvalValue;

/// The names each design gives the inputs it is computed at.
const AMONG: &str = "\
const texts: list[text] = [\"\", \"a\", \"b\", \"ab\", \"ba\", \"aab\", \"aba\", \"a b\", \" a \", \"a\\nb\", \"a\r\\nb\\n\", \"\\n\", \"a\r\", \"a.b.a\", \"..\", \"é/é\", \"Ab É\"]
const lists: list[list[int]] = [[], [1], [1, 1], [1, 2], [2, 1], [1, 2, 1], [2, 2, 1], [3, 1, 2], [1, 2, 3, 1]]
const few: list[set[int]] = [{}, {0}, {1}, {2}, {0, 1}, {0, 2}, {1, 2}, {0, 1, 2}]
const alike: list[map[int, int]] = each s ∈ few · (each k ∈ s · (k, 1))
const unlike: list[map[int, int]] = each s ∈ few · (each k ∈ s · (k, k + 1))
";

/// Each function std states something of with no proof, and the members each
/// of its parameters takes.
const INPUTS: [(&str, &[(&str, &str)]); 20] = [
    ("zip", &[("a", "lists"), ("b", "lists")]),
    ("split_once", &[("t", "texts"), ("s", "texts")]),
    (
        "split",
        &[("t", "texts"), ("s", "(each s ∈ texts where s ≠ \"\" · s)")],
    ),
    ("split_lines", &[("t", "texts")]),
    ("head", &[("t", "texts"), ("n", "-2 .. 4")]),
    ("tail", &[("t", "texts"), ("n", "-2 .. 4")]),
    ("trim_end", &[("t", "texts")]),
    ("lower", &[("t", "texts")]),
    ("words", &[("t", "texts")]),
    ("chars", &[("t", "texts")]),
    ("decimal", &[("n", "-20 .. 1200")]),
    ("dedupe", &[("l", "lists")]),
    ("ordered_union", &[("a", "lists"), ("b", "lists")]),
    (
        "union_all",
        &[("ss", "[{}, {{}}, {{0}, {1, 2}}, {{0, 1}, {1}}]")],
    ),
    ("values", &[("m", "alike ++ unlike")]),
    ("entries", &[("m", "alike ++ unlike")]),
    ("fresh", &[("s", "few")]),
    ("median", &[("l", "lists")]),
    ("reach", &[("es", "graphs"), ("from", "few")]),
    // It gives no list where the graph has a cycle.
    (
        "topo_order",
        &[
            ("es", "(each g ∈ graphs where acyclic(g) · g)"),
            ("l", "lists"),
        ],
    ),
];

/// The words of `text`, each with what stands after it up to the next.
fn words(text: &str) -> impl Iterator<Item = (&str, &str)> {
    let apart = |c: char| !c.is_alphanumeric() && c != '_';
    text.split_inclusive(apart)
        .map(move |part| part.split_at(part.trim_end_matches(apart).len()))
}

/// What std states of what a function gives, as its module writes it.
struct Stated<'t> {
    name: &'t str,
    /// Its type parameters with their brackets, where it has some.
    generic: &'t str,
    /// Its parameters, without their brackets.
    params: &'t str,
    /// The type of what it gives.
    gives: &'t str,
    /// What is stated, of `self` or of `result`.
    states: String,
}

impl<'t> Stated<'t> {
    /// What the function that `text` starts with states with no proof: none
    /// where it states nothing so.
    fn of(text: &'t str) -> Option<Stated<'t>> {
        let next = text.match_indices('\n').map(|(at, _)| at);
        let mut next = next.filter(|at| text[at + 1..].starts_with(char::is_alphabetic));
        let (head, rest) = text[..next.next().unwrap_or(text.len())].split_once('(')?;
        let (name, generic) = head.split_at(head.find('[').unwrap_or(head.len()));
        let (params, rest) = rest.split_once(") → ")?;
        let (contract, rules) = rest.split_once("\n  given ")?;
        let (gives, contract) = contract.split_once(" ∈ ")?;
        let mut states = format!("({})", contract.split_once(" where ")?.1);
        for rule in rules.split("\n  rule ").skip(1) {
            write!(states, " ∧ ({})", said_by(rule)?).expect("a text");
        }
        Some(Stated {
            name,
            generic,
            params,
            gives,
            states,
        })
    }

    /// `text` of the function with each of its type parameters an int, and the
    /// value it is about named `about`.
    fn at_ints<'n>(&'n self, text: &'n str, about: &'n str) -> String {
        let generic: BTreeSet<&str> = words(self.generic).map(|(word, _)| word).collect();
        let mut out = String::new();
        for (word, after) in words(text) {
            out.push_str(match word {
                "self" | "result" => about,
                word if !word.is_empty() && generic.contains(word) => "int",
                word => word,
            });
            out.push_str(after);
        }
        out
    }

    /// A design whose const `holds` says whether what `module`, whose text is
    /// `source`, states of the function holds at each of the `inputs`.
    fn design(&self, (module, source): (&str, &str), inputs: &[(&str, &str)]) -> String {
        let mut text = String::from("# fair\n");
        for import in source.lines().filter(|line| line.starts_with("use ")) {
            writeln!(text, "{import}").expect("a text");
        }
        if module != "core" {
            let used: BTreeSet<&str> = [self.name, self.params, self.gives, &self.states]
                .into_iter()
                .flat_map(|text| words(text).map(|(word, _)| word))
                .collect();
            let declared = (source.lines())
                .filter_map(|line| line.strip_prefix("fn ").or(line.strip_prefix("record ")))
                .filter_map(|line| words(line).next())
                .map(|(name, _)| name)
                .filter(|name| used.contains(name));
            let names: Vec<&str> = declared.collect();
            writeln!(text, "use std.{module} {{ {} }}", names.join(", ")).expect("a text");
        }
        text.push_str(AMONG);
        if module == "graph" {
            text.push_str(&graphs());
        }
        // A condition on a parameter's type is about the parameter.
        let params = self.at_ints(self.params, "self");
        let gives = self.at_ints(self.gives, "self");
        // What holds of every set of ints is computed at each of a few.
        let states = (self.at_ints(&self.states, "it")).replace("∈ set[int]", "∈ few");
        write!(
            text,
            "fn stated({params}, it: {gives}) = ({states})\nconst holds: bool = "
        )
        .expect("a text");
        for (param, members) in inputs {
            write!(text, "∀ {param} ∈ {members} · ").expect("a text");
        }
        let args: Vec<&str> = inputs.iter().map(|(param, _)| *param).collect();
        let args = args.join(", ");
        writeln!(text, "stated({args}, {}({args}))", self.name).expect("a text");
        text
    }
}

/// What the rule that `text` starts with says, its condition implying the rest.
fn said_by(text: &str) -> Option<String> {
    let (rule, _) = text.split_once("\n    via ").unwrap_or((text, ""));
    let (head, then) = rule.split_once(" then ")?;
    Some(match head.split_once(" when ") {
        Some((_, when)) => format!("({when}) ⇒ ({then})"),
        None => then.to_owned(),
    })
}

/// Every graph of the edges between the nodes 0, 1 and 2.
fn graphs() -> String {
    let edges: Vec<String> = (0..9)
        .map(|at| format!("edge {{ from = {}, to = {} }}", at / 3, at % 3))
        .collect();
    let graphs: Vec<String> = (0..1 << edges.len())
        .map(|held: usize| {
            let of = edges.iter().enumerate();
            let of = of.filter(|(at, _)| held >> at & 1 == 1);
            let of: Vec<&str> = of.map(|(_, edge)| edge.as_str()).collect();
            format!("{{ {} }}", of.join(", "))
        })
        .collect();
    let graphs = graphs.join(", ");
    format!("const graphs: list[set[edge[int]]] = [{graphs}]\n")
}

/// Whether the const `holds` of the design `text` is true.
fn holds(text: &str) -> Result<bool, String> {
    let within = fair_deliver::fixture::design(&[("a/x.fair", text)]).interpreted;
    let holds = (within.model().declared_by_design::<kind::Const>())
        .find(|declared| declared.name().as_str() == "holds")
        .and_then(|holds| holds.sound())
        .ok_or("the design does not read")?;
    match Eval::over(&within).value(holds.root()) {
        Ok(value) => match value.into_raw() {
            EvalValue::Truth(holds) => Ok(holds),
            other => Err(format!("{other:?}")),
        },
        Err(why) => Err(format!("{:?}", why.into_raw())),
    }
}

#[test]
fn what_std_states_of_a_function_with_no_proof_holds_of_what_is_computed() {
    let mut met = BTreeSet::new();
    let mut wrong = Vec::new();
    for (module, source) in fair_deliver::fixture::std().modules() {
        let module = module.as_str();
        for stated in source.split("\nfn ").skip(1).filter_map(Stated::of) {
            let Some((name, inputs)) = INPUTS.iter().find(|(name, _)| *name == stated.name) else {
                wrong.push(format!("std.{module}.{}: no input", stated.name));
                continue;
            };
            met.insert(*name);
            match holds(&stated.design((module, source), inputs)) {
                Ok(true) => {}
                Ok(false) => wrong.push(format!("std.{module}.{name}: false")),
                Err(why) => wrong.push(format!("std.{module}.{name}: {why}")),
            }
        }
    }
    for (name, _) in INPUTS.iter().filter(|(name, _)| !met.contains(name)) {
        wrong.push(format!("{name}: std states nothing of it"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_statement_that_is_false_at_one_input_is_found() {
    let source = "fn decimal(n: int) → text\n  given decimal\n";
    let inputs = [("n", "-1 .. 9")];
    let stated = |contract: &str, rule: &str| {
        let block = format!(
            "decimal(n: int) → text ∈ text where {contract}\n  given decimal\n  rule r must {rule}\n"
        );
        let stated = Stated::of(&block).expect("a contract");
        holds(&stated.design(("strings", source), &inputs))
    };
    let (is_a_letter, always) = ("n < 0 ∨ length(self) = 1", "then true");
    assert_eq!(stated(is_a_letter, always), Ok(true));
    assert_eq!(stated("length(self) = 1", always), Ok(false));
    let of_zero_up = "when 0 ≤ n then length(result) = 1";
    assert_eq!(stated(is_a_letter, of_zero_up), Ok(true));
    assert_eq!(stated(is_a_letter, "then length(result) = 1"), Ok(false));
}
