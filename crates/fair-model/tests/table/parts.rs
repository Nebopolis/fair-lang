//! The parts that cells are composed of: what a design states, what a run
//! does, and where the value they speak of is held. Each part is one file, and
//! `README.md` beside them says how to write one.

use std::collections::BTreeMap;
use std::path::Path;

use fair_form::Toml;
use fair_os::Disk;
use serde::Deserialize;

/// Where a statement stands, which says what its names read.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stand {
    /// A rule at the top of the folder.
    Folder,
    /// A rule under the component.
    Component,
    /// A rule under the machine.
    Machine,
    /// A rule under the effect or the definition that writes.
    Call,
    /// The `where` of the record that holds the place.
    Record,
    /// The type of the place.
    Type,
}

impl Stand {
    pub(crate) const ALL: [Stand; 6] = [
        Stand::Folder,
        Stand::Component,
        Stand::Machine,
        Stand::Call,
        Stand::Record,
        Stand::Type,
    ];

    pub(crate) const fn word(self) -> &'static str {
        match self {
            Stand::Folder => "folder",
            Stand::Component => "component",
            Stand::Machine => "machine",
            Stand::Call => "call",
            Stand::Record => "record",
            Stand::Type => "type",
        }
    }
}

/// Where a value is held.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Place {
    /// What it is, in a few words.
    pub(crate) says: String,
    /// The guide's section and bullet that says how it is read and written.
    pub(crate) guide: String,
    /// Whether a start of the process leaves it as it was.
    pub(crate) kept: bool,
    /// Its type, and two values of it.
    #[serde(default = "int")]
    pub(crate) r#type: String,
    #[serde(default = "one")]
    pub(crate) a: String,
    #[serde(default = "two")]
    pub(crate) b: String,
    /// Whether its type has no value but those two.
    #[serde(default)]
    pub(crate) only_two: bool,

    /// What fills the holes of a step's design that bear these names.
    #[serde(default)]
    pub(crate) fills: BTreeMap<String, String>,
    /// What the `writes` of a call names.
    pub(crate) path: String,
    /// What a call states instead, where the target of a transition writes the place.
    #[serde(default)]
    pub(crate) by_target: Option<String>,
    /// How a transition reads the record that holds it.
    #[serde(default)]
    pub(crate) holder: Option<String>,
    /// What says that it becomes `{value}`, by where that stands, where it is not what
    /// `read` gives that does.
    #[serde(default)]
    pub(crate) sets: BTreeMap<Stand, String>,
    /// The same that says that it stays as it was, where `sets` cannot say so.
    #[serde(default)]
    pub(crate) stays: BTreeMap<Stand, String>,

    /// How a statement reads it, by where it stands, with `{'}` where the prime goes.
    pub(crate) read: BTreeMap<Stand, String>,
    /// What stands before a condition over it, where it is one of many.
    #[serde(default)]
    pub(crate) each: BTreeMap<Stand, String>,
    /// Why nothing that stands there reads it, for each place to stand that `read` leaves out.
    #[serde(default)]
    pub(crate) lacks: BTreeMap<Stand, String>,
}

fn int() -> String {
    "int".to_owned()
}

fn one() -> String {
    "1".to_owned()
}

fn two() -> String {
    "2".to_owned()
}

/// A kind of step.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Step {
    /// What it is, in a few words.
    pub(crate) says: String,
    /// The guide's section and bullet that says what it does.
    pub(crate) guide: String,
    /// Where the guide also reads another way, how.
    #[serde(default)]
    pub(crate) unclear: Option<String>,
    /// The whole design around it, with holes for the other parts.
    pub(crate) design: String,
    /// What a `when` names it by.
    #[serde(default)]
    pub(crate) occasion: Option<String>,
    /// The machine that a rule outside it is written `for`, where its occasion is an event.
    #[serde(default)]
    pub(crate) machine: Option<String>,
    /// What the place holds `next`, after it, by what it holds `now` and the `value` written.
    pub(crate) does: String,
    /// The same of the other steps of the design, those that its occasion does not name.
    #[serde(default)]
    pub(crate) others: Vec<String>,
    /// The same of the steps that a rule of every step asks nothing of where it stands
    /// deeper: at `component` those of its other machines, and at `folder` those of other
    /// components.
    #[serde(default)]
    pub(crate) beyond: BTreeMap<Stand, Vec<String>>,
    /// The same of the call that writes the place, where it does more than write the value.
    #[serde(default)]
    pub(crate) call: Option<String>,
    /// The same of the design's other calls, which the type of the place is asked of too.
    #[serde(default)]
    pub(crate) calls: Vec<String>,
    /// What stands under the record that holds the place.
    #[serde(default)]
    pub(crate) under: String,
    /// Where the lines stand that say what the call writes.
    #[serde(default = "call")]
    pub(crate) sets_at: Stand,
    /// What stands before the place where the call reads it, such as `self.`.
    #[serde(default)]
    pub(crate) before: String,
    /// What the call writes, where it is not the `{value}` alone, such as what another call
    /// gave.
    #[serde(default)]
    pub(crate) gives: Option<String>,
    /// Whether what it writes is any value of the type that it `gives`.
    #[serde(default)]
    pub(crate) is_any: bool,
    /// Why the design has no such hole, for each that it leaves out.
    #[serde(default)]
    pub(crate) lacks: BTreeMap<String, String>,
}

fn call() -> Stand {
    Stand::Call
}

impl Step {
    /// Whether its design has the hole `name`.
    pub(crate) fn has(&self, name: &str) -> bool {
        let hole = format!("{{{name}}}");
        self.design.contains(&hole) || self.under.contains(&hole)
    }

    /// Whether what it does turns on what a cell has it write.
    pub(crate) fn writes_value(&self) -> bool {
        let beyond = self.beyond.values().flatten();
        let mut moves = [&self.does].into_iter().chain(&self.others).chain(beyond);
        moves.any(|one| one.contains("value") || one.contains("(put "))
    }

    /// What the call does that writes the place, where the design has one.
    pub(crate) fn call(&self) -> Option<&str> {
        let writes = self.writes_value().then_some("(= next value)");
        self.call.as_deref().or(writes)
    }
}

/// What a statement speaks of.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Over {
    /// One state. It is taken to hold before a step.
    State,
    /// A step.
    Step,
}

/// What a step writes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Writes {
    A,
    B,
    /// What the place holds.
    Now,
    /// Nothing: no rule of the call says what the place becomes.
    Nothing,
}

impl Writes {
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Writes::A => "a",
            Writes::B => "b",
            Writes::Now => "now",
            Writes::Nothing => "nothing",
        }
    }
}

/// Something a design states of a place.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Statement {
    /// What it is, in a few words.
    pub(crate) says: String,
    /// The guide's section and bullet that says what it means.
    pub(crate) guide: String,
    /// Each place it may stand at.
    pub(crate) stands: Vec<Stand>,
    pub(crate) over: Over,
    /// The lines that state it.
    pub(crate) text: String,
    /// Lines that it needs at the top of the folder, such as a type or a const.
    #[serde(default)]
    pub(crate) folder: String,
    /// Lines that it needs beside it, and under the component where it stands under the
    /// machine, such as a function.
    #[serde(default)]
    pub(crate) beside: String,
    /// What they say, as a formula over `now`, `next`, `a` and `b`.
    pub(crate) claim: String,
    /// What the steps write, a design for each: one that keeps it true, one that makes it false.
    pub(crate) writes: Vec<Writes>,
}

/// Parts that no design has together, each named where it is meant.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cannot {
    #[serde(default)]
    pub(crate) statement: Option<String>,
    #[serde(default)]
    pub(crate) stands: Option<Stand>,
    #[serde(default)]
    pub(crate) step: Option<String>,
    #[serde(default)]
    pub(crate) place: Option<String>,
    /// What stands against them.
    pub(crate) why: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Cannots {
    cannot: Vec<Cannot>,
}

/// Every part, each by the name of its file.
#[derive(Debug)]
pub(crate) struct Parts {
    pub(crate) places: BTreeMap<String, Place>,
    pub(crate) steps: BTreeMap<String, Step>,
    pub(crate) statements: BTreeMap<String, Statement>,
    pub(crate) cannot: Vec<Cannot>,
}

/// The folder of the parts.
pub(crate) fn folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/table")
}

/// What the file `at` holds.
pub(crate) fn file<T: serde::de::DeserializeOwned>(at: &Path) -> T {
    let read = Disk::read::<Toml<T>>(at).expect("a part reads");
    let read = read
        .present()
        .unwrap_or_else(|why| panic!("{}: {why}", at.display()));
    read.unwrap_or_else(|| panic!("{} is there", at.display()))
        .0
}

/// The parts of the folder `kind`, each by the name of its file.
pub(crate) fn each<T: serde::de::DeserializeOwned>(kind: &str) -> BTreeMap<String, T> {
    let listed = Disk::list(&folder().join(kind)).expect("the parts read");
    let parts = listed.expect("the parts are there").into_iter().map(|one| {
        let name = one.path().file_stem().expect("a part has a name");
        (name.display().to_string(), file(one.path()))
    });
    parts.collect()
}

impl Parts {
    /// Every part there is.
    ///
    /// # Panics
    /// A part that does not say what it is, where the guide says so, or how it
    /// is read from each place to stand, and an exception that names no part.
    pub(crate) fn read() -> Parts {
        let parts = Parts {
            places: each("places"),
            steps: each("steps"),
            statements: each("statements"),
            cannot: file::<Cannots>(&folder().join("cannot.toml")).cannot,
        };
        let places = parts
            .places
            .iter()
            .map(|(name, one)| (name, &one.says, &one.guide));
        let steps = parts
            .steps
            .iter()
            .map(|(name, one)| (name, &one.says, &one.guide));
        let statements = (parts.statements.iter()).map(|(name, one)| (name, &one.says, &one.guide));
        for (name, says, guide) in places.chain(steps).chain(statements) {
            assert!(
                !says.is_empty() && !guide.is_empty(),
                "{name} says what it is"
            );
        }
        for (name, place) in &parts.places {
            for stand in Stand::ALL {
                let is_read = match stand {
                    Stand::Type => place.fills.values().any(|fills| fills.contains("{type}")),
                    _ => place.read.contains_key(&stand),
                };
                let is_one = is_read != place.lacks.contains_key(&stand);
                assert!(
                    is_one,
                    "the place {name} reads at the {} or says why not",
                    stand.word()
                );
            }
            let has_record = place.read.contains_key(&Stand::Record) && place.by_target.is_none();
            assert_eq!(
                has_record,
                place.holder.is_some(),
                "the place {name} names its holder"
            );
        }
        for (name, step) in &parts.steps {
            // A call with no arguments is made with any, which is not what a part means.
            let puts: [(&str, &[&str]); 2] = [
                ("effect put", &["{params}", "_"]),
                (" do put", &["{args}", "{forward}", "_"]),
            ];
            for (part, holes) in puts {
                let mut after = step.design.split(part).skip(1);
                let is_filled = after.all(|rest| holes.iter().any(|hole| rest.starts_with(hole)));
                assert!(is_filled, "the step {name} has {} after {part}", holes[0]);
            }
            let has_own = ["set", "becomes"].iter().any(|hole| step.has(hole));
            let is_told = match &step.gives {
                Some(gives) => gives.contains("{value}") || step.has("value"),
                None => has_own,
            };
            assert_eq!(
                is_told,
                step.writes_value(),
                "the step {name} writes the value it reads"
            );
        }
        for one in &parts.cannot {
            let named = [
                one.place
                    .as_ref()
                    .map(|name| parts.places.contains_key(name)),
                one.step.as_ref().map(|name| parts.steps.contains_key(name)),
                (one.statement.as_ref()).map(|name| parts.statements.contains_key(name)),
            ];
            let is_there = named.iter().all(|is_there| is_there.unwrap_or(true));
            assert!(
                is_there && !one.why.is_empty(),
                "{one:?} names a part that is there"
            );
        }
        parts
    }
}
