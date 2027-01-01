//! A cell of the table: one statement at one place to stand, one kind of step
//! and one kind of place. It has a design for each value the step can write, and
//! a question that says whether the statement is true in it.

use std::collections::BTreeMap;

use crate::parts::{Over, Parts, Place, Stand, Statement, Step, Writes};

/// Why a cell has no design.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum NoDesign {
    /// No design has its parts together, for the reason a part gives.
    Cannot(String),
    /// A part leaves something out without a reason, or asks for what is not there.
    Faulty(String),
}

/// The holes that the design of a step may leave out, each with a reason, and
/// what fills one where no part says otherwise.
const HOLES: [(&str, &str); 10] = [
    ("component", ""),
    ("states", "phase"),
    ("fields", ""),
    ("where", ""),
    ("over", "work.state"),
    ("runs", ""),
    ("at folder", ""),
    ("at component", ""),
    ("at machine", ""),
    ("at call", ""),
];

/// One cell.
#[derive(Clone, Copy)]
pub(crate) struct Cell<'p> {
    pub(crate) statement: (&'p str, &'p Statement),
    pub(crate) stand: Stand,
    pub(crate) step: (&'p str, &'p Step),
    pub(crate) place: (&'p str, &'p Place),
}

/// One design of a cell.
#[derive(Clone, Debug)]
pub(crate) struct Composed {
    pub(crate) writes: Writes,
    pub(crate) text: String,
    /// A question to Z3, which finds a model where the statement is false in it.
    pub(crate) asks: String,
}

impl Parts {
    /// Every cell, in order.
    pub(crate) fn cells(&self) -> Vec<Cell<'_>> {
        let mut cells = Vec::new();
        for (statement, says) in &self.statements {
            for stand in &says.stands {
                for (step, does) in &self.steps {
                    for (place, holds) in &self.places {
                        cells.push(Cell {
                            statement: (statement, says),
                            stand: *stand,
                            step: (step, does),
                            place: (place, holds),
                        });
                    }
                }
            }
        }
        cells
    }

    /// The designs of `cell`, each text once.
    ///
    /// # Errors
    /// Why it has none.
    pub(crate) fn designs(&self, cell: &Cell<'_>) -> Result<Vec<Composed>, NoDesign> {
        let is =
            |asked: &Option<String>, name: &str| asked.as_deref().is_none_or(|one| one == name);
        let listed = self.cannot.iter().find(|one| {
            is(&one.statement, cell.statement.0)
                && one.stands.is_none_or(|stand| stand == cell.stand)
                && is(&one.step, cell.step.0)
                && is(&one.place, cell.place.0)
        });
        if let Some(listed) = listed {
            return Err(NoDesign::Cannot(listed.why.clone()));
        }
        let mut designs: Vec<Composed> = Vec::new();
        for writes in &cell.statement.1.writes {
            let text = cell.design(*writes)?;
            if designs.iter().all(|one| one.text != text) {
                designs.push(Composed {
                    writes: *writes,
                    text,
                    asks: cell.asks(*writes),
                });
            }
        }
        Ok(designs)
    }
}

/// What a design has in the holes that say what a step writes.
struct Sets {
    to: String,
    set: String,
    becomes: String,
}

impl Sets {
    /// What fills `hole`.
    fn of(self, hole: &str) -> Result<String, NoDesign> {
        match hole {
            "to" => Ok(self.to),
            "set" => Ok(self.set),
            "becomes" => Ok(self.becomes),
            _ => Err(NoDesign::Faulty(format!("nothing fills {hole}"))),
        }
    }
}

impl Cell<'_> {
    pub(crate) fn name(&self) -> String {
        let (statement, step, place) = (self.statement.0, self.step.0, self.place.0);
        format!("{statement} {} {step} {place}", self.stand.word())
    }

    /// How what stands at `stand` reads the place, before the step or `after` it.
    fn read(&self, stand: Stand, after: bool) -> Result<String, NoDesign> {
        let (place, step) = (self.place.1, self.step.1);
        // What stands under the call reads as the call does.
        let (stand, before) = if stand == Stand::Call {
            (step.sets_at, step.before.as_str())
        } else {
            (stand, "")
        };
        if let Some(why) = place.lacks.get(&stand) {
            return Err(NoDesign::Cannot(why.clone()));
        }
        if after && place.each.contains_key(&stand) {
            let why = "13, Calls a rule names: a member's place takes no prime";
            return Err(NoDesign::Cannot(why.to_owned()));
        }
        // Each place says how it is read at each place to stand but its own type.
        let read = place.read.get(&stand).map_or("", String::as_str);
        Ok(before.to_owned() + &read.replace("{'}", if after { "'" } else { "" }))
    }

    /// `text` of the statement, where it stands at `stand`.
    fn stated(&self, text: &str, stand: Stand) -> Result<String, NoDesign> {
        let (place, step) = (self.place.1, self.step.1);
        fill(text, &|hole| match hole {
            "now" => self.read(stand, false),
            "next" => self.read(stand, true),
            "each" => Ok(place.each.get(&stand).cloned().unwrap_or_default()),
            "type" => Ok(place.r#type.clone()),
            "a" => Ok(place.a.clone()),
            "b" => Ok(place.b.clone()),
            "occasion" => step.occasion.clone().ok_or_else(|| self.lacks("occasion")),
            "for" => Ok(match (&step.machine, stand) {
                (Some(machine), Stand::Folder) => format!(" for worker.{machine}"),
                (Some(machine), Stand::Component) => format!(" for {machine}"),
                _ => String::new(),
            }),
            _ => Err(NoDesign::Faulty(format!("nothing fills {hole}"))),
        })
    }

    /// Why the step's design has nothing for `hole`.
    fn lacks(&self, hole: &str) -> NoDesign {
        match self.step.1.lacks.get(hole) {
            Some(why) => NoDesign::Cannot(why.clone()),
            None => NoDesign::Faulty(format!("{} says nothing of {hole}", self.step.0)),
        }
    }

    /// The value that `writes` names, as the call reads it.
    fn value(&self, writes: Writes) -> Result<String, NoDesign> {
        match writes {
            Writes::A => Ok(self.place.1.a.clone()),
            Writes::B => Ok(self.place.1.b.clone()),
            Writes::Now | Writes::Nothing => self.read(Stand::Call, false),
        }
    }

    /// What the call itself writes: what the step says that it gives, or the value alone.
    fn given(&self, writes: Writes) -> Result<String, NoDesign> {
        let Some(gives) = &self.step.1.gives else {
            return self.value(writes);
        };
        let is_whole = self.step.1.is_any && !self.place.1.sets.is_empty();
        if is_whole || !self.place.1.stays.is_empty() {
            let why = "10, Stated outcomes: a rule states the whole of it, and what is given here is one entry";
            return Err(NoDesign::Cannot(why.to_owned()));
        }
        let forward = self.place.1.fills.get("forward");
        fill(gives, &|hole| match hole {
            "value" => self.value(writes),
            "type" => Ok(self.place.1.r#type.clone()),
            "forward" => Ok(forward.map_or("()", String::as_str).to_owned()),
            _ => Err(NoDesign::Faulty(format!("nothing fills {hole}"))),
        })
    }

    /// What says that the place becomes what `writes` names, which is given as `value`.
    fn sets(&self, writes: Writes, value: &str) -> Result<Sets, NoDesign> {
        let (place, step) = (self.place.1, self.step.1);
        let stand = step.sets_at;
        let busy = "busy".to_owned();
        let (to, becomes) = match (&place.by_target, writes) {
            (_, Writes::Nothing) => {
                return Ok(Sets {
                    to: busy,
                    set: String::new(),
                    becomes: "true".to_owned(),
                });
            }
            (Some(call), Writes::A) => (place.a.clone(), call.clone()),
            (Some(call), Writes::B) => (place.b.clone(), call.clone()),
            // A transition that leaves its machine where it is stays there.
            (Some(call), Writes::Now) => ("stay".to_owned(), call.clone()),
            (None, _) => {
                let stays = place.stays.get(&stand).filter(|_| writes == Writes::Now);
                let becomes = if let Some(sets) = stays.or_else(|| place.sets.get(&stand)) {
                    step.before.clone() + &sets.replace("{value}", value)
                } else {
                    let sign = if step.is_any { ":∈" } else { ":=" };
                    format!("{} {sign} {value}", self.read(Stand::Call, true)?)
                };
                (busy, becomes)
            }
        };
        Ok(Sets {
            to,
            set: format!("rule r_set must then {becomes}"),
            becomes,
        })
    }

    /// The design whose step writes what `writes` names.
    fn design(&self, writes: Writes) -> Result<String, NoDesign> {
        let (place, step) = (self.place.1, self.step.1);
        if let Some(why) = place.lacks.get(&self.stand) {
            return Err(NoDesign::Cannot(why.clone()));
        }
        let statement = self.statement.1;
        let mut text = self.stated(&statement.text, self.stand)?;
        let mut holes: BTreeMap<&str, String> = HOLES
            .iter()
            .map(|(hole, fills)| (*hole, (*fills).to_owned()))
            .collect();
        for hole in ["uses", "folder", "params", "args", "under"] {
            holes.insert(hole, String::new());
        }
        holes.insert("forward", "()".to_owned());
        let is_in_record = step.sets_at == Stand::Record;
        let path = match step.sets_at {
            Stand::Record => self.read(Stand::Record, false)?,
            // From the folder, what is under the component is named through it.
            Stand::Folder if self.read(Stand::Folder, false)?.contains("worker.") => {
                format!("worker.{}", place.path)
            }
            _ => place.path.clone(),
        };
        holes.insert("path", path);
        let is_given = place.fills.contains_key("params");
        if is_given && !is_in_record && step.has("path") && !step.has("params") {
            return Err(self.lacks("params"));
        }
        match (&place.holder, is_in_record) {
            (Some(holder), _) => _ = holes.insert("holder", holder.clone()),
            (None, false) => {}
            (None, true) => {
                let why = "The target of a transition writes it, and no op of its record.";
                return Err(NoDesign::Cannot(why.to_owned()));
            }
        }
        if !statement.beside.is_empty() {
            if self.stand == Stand::Machine {
                let beside = self.stated(&statement.beside, Stand::Component)?;
                holes.insert("at component", beside);
            } else {
                text = self.stated(&statement.beside, self.stand)? + "\n" + &text;
            }
        }
        if !matches!(self.stand, Stand::Type | Stand::Record) {
            let (hole, _) = (HOLES.iter())
                .find(|(hole, _)| *hole == format!("at {}", self.stand.word()))
                .ok_or_else(|| self.lacks("a place to stand"))?;
            holes.insert(hole, text.clone());
        }
        let under = self.filled(&step.under, &holes, writes)?;
        let typed = |one: &str| {
            fill(one, &|hole| match (hole, self.stand) {
                ("under", _) => Ok(under.clone()),
                ("type", Stand::Type) => Ok(text.clone()),
                ("type", _) => Ok(place.r#type.clone()),
                ("where", Stand::Record) => Ok(format!(" where {text}")),
                ("where", _) => Ok(String::new()),
                _ => Err(NoDesign::Faulty(format!("nothing fills {hole}"))),
            })
        };
        for (hole, fills) in &place.fills {
            if !holes.contains_key(hole.as_str()) {
                return Err(NoDesign::Faulty(format!("no step has a hole {hole}")));
            }
            holes.insert(hole, typed(fills)?);
        }
        if !statement.folder.is_empty() {
            let lines = self.stated(&statement.folder, Stand::Folder)?;
            let folder = holes.entry("folder").or_default();
            *folder = format!("{lines}\n{folder}");
        }
        // A step that writes a place that outlives memory must live in a lifespan.
        // Non-restart/crash steps use a clean-only lifespan (`cuts = none`) so they
        // do not gain mid-step cuts unrelated to the step under test.
        if place.kept && !step.design.contains("via process.runs") {
            let life = concat!(
                "enum table_life_ev = ended\n",
                "record table_life {}\n",
                "  via attr { on = { folder } }\n",
                "  via lifespan { ends = table_life_ev.ended }\n",
                "via table_life",
            );
            let folder = holes.entry("folder").or_default();
            *folder = format!("{life}\n{folder}");
        }
        for (hole, usual) in HOLES {
            if !step.has(hole) && holes[hole] != usual {
                return Err(self.lacks(hole));
            }
        }
        // The target writes the place, so the design has to have one.
        if place.by_target.is_some() && step.call().is_some() && !step.has("to") {
            return Err(self.lacks("to"));
        }
        self.filled(&step.design, &holes, writes)
    }

    /// `text` of the step with its holes filled, where the step writes what `writes` names.
    fn filled(
        &self,
        text: &str,
        holes: &BTreeMap<&str, String>,
        writes: Writes,
    ) -> Result<String, NoDesign> {
        fill(text, &|hole| {
            if let Some(fills) = holes.get(hole) {
                return Ok(fills.clone());
            }
            match hole {
                "type" => return Ok(self.place.1.r#type.clone()),
                "a" => return Ok(self.place.1.a.clone()),
                "b" => return Ok(self.place.1.b.clone()),
                "now" => return self.read(Stand::Call, false),
                "next" => return self.read(Stand::Call, true),
                "value" => return self.value(writes),
                _ => {}
            }
            let (part, writes) = match hole.split_once(' ') {
                None => {
                    let given = self.given(writes)?;
                    return self.sets(writes, &given)?.of(hole);
                }
                Some((part, "a")) => (part, Writes::A),
                Some((part, "b")) => (part, Writes::B),
                Some((part, "now")) => (part, Writes::Now),
                Some(_) => return Err(NoDesign::Faulty(format!("nothing fills {hole}"))),
            };
            self.sets(writes, &self.value(writes)?)?.of(part)
        })
    }

    /// The question whether some step of the design makes the statement false.
    fn asks(&self, writes: Writes) -> String {
        let (statement, place, step) = (self.statement.1, self.place.1, self.step.1);
        let value = match writes {
            Writes::A => "a",
            Writes::B => "b",
            Writes::Now | Writes::Nothing => "now",
        };
        // What the call leaves where the place held `it`.
        let puts = if value == "now" { "it" } else { value };
        let claim = &statement.claim;
        let is_of_state = statement.over == Over::State;
        // It holds before the step.
        let given = if is_of_state { claim } else { "true" };
        let is_kept = place.kept;
        let names_end = statement.text.contains("{occasion}");
        let breaks = |does: &str| {
            let read = if is_of_state {
                "((now next))"
            } else {
                "((now now))"
            };
            format!("(and {does} (let {read} (not {claim})))")
        };
        let mut moves = Vec::new();
        let is_type = matches!(self.stand, Stand::Record | Stand::Type);
        // A rule of a call speaks of no step. A type is asked of what each call leaves too.
        if is_type || self.stand == Stand::Call {
            moves.extend(step.call().map(breaks));
        }
        if is_type {
            moves.extend(step.calls.iter().map(|one| breaks(one)));
        }
        if self.stand != Stand::Call {
            moves.push(breaks(&step.does));
            // One that names an occasion speaks of no other step.
            if !statement.text.contains("{occasion}") {
                moves.extend(step.others.iter().map(|one| breaks(one)));
                for (from, steps) in &step.beyond {
                    // `Stand` is in order of depth, from the folder in.
                    if is_of_state || self.stand <= *from {
                        moves.extend(steps.iter().map(|one| breaks(one)));
                    }
                }
            }
        }
        // What no rule says of a value is that it is of its type.
        let typed = if is_type {
            format!("(let ((now it)) {claim})")
        } else {
            "true".to_owned()
        };
        let idle = match place.by_target {
            Some(_) => "(= it first)",
            None => "true",
        };
        let values = if place.only_two {
            "(and (or (= now a) (= now b)) (or (= next a) (= next b)))"
        } else {
            "true"
        };
        format!(
            "(push)\n(define-fun kept () Bool {})\n(define-fun names_end () Bool {})\n\
             (define-fun by_target () Bool {})\n\
             (define-fun idle ((it Value)) Bool {idle})\n(define-fun value () Value {value})\n\
             (define-fun put ((it Value)) Value {puts})\n\
             (define-fun typed ((it Value)) Bool {typed})\n\
             (assert {values})\n(assert {given})\n(assert (or {}))\n(check-sat)\n(pop)\n",
            is_kept,
            names_end,
            place.by_target.is_some(),
            moves.join(" ")
        )
    }
}

/// `text` with each hole `{name}` as `by` says. What a hole alone on its line
/// says stands at the indent of the line, and the line goes where it says
/// nothing.
///
/// # Errors
/// The first hole that `by` does not fill.
fn fill(text: &str, by: &dyn Fn(&str) -> Result<String, NoDesign>) -> Result<String, NoDesign> {
    let mut out = String::new();
    for line in text.lines() {
        let bare = line.trim_start_matches(' ');
        let indent = &line[..line.len() - bare.len()];
        let alone = hole(bare).filter(|(before, _, after)| before.is_empty() && after.is_empty());
        if let Some((_, name, _)) = alone {
            for line in by(name)?.lines() {
                out.push_str(indent);
                out.push_str(line);
                out.push('\n');
            }
            continue;
        }
        let mut rest = line;
        while let Some((before, name, after)) = hole(rest) {
            out.push_str(before);
            out.push_str(&by(name)?);
            rest = after;
        }
        out.push_str(rest);
        out.push('\n');
    }
    if !text.ends_with('\n') {
        out.truncate(out.trim_end_matches('\n').len());
    }
    Ok(out)
}

/// The first hole of `text`, with what is before and after it. A design's own
/// `{` has a blank after it.
fn hole(text: &str) -> Option<(&str, &str, &str)> {
    let (at, _) = text.match_indices('{').find(|(at, _)| {
        (text[at + 1..].chars().next()).is_some_and(|first| first.is_ascii_lowercase())
    })?;
    let end = at + text[at..].find('}')?;
    Some((&text[..at], &text[at + 1..end], &text[end + 1..]))
}
