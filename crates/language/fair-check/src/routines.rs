//! What a function's or an effect's own body owes its signature: the calls
//! of a function that calls itself end, an effect's rules and calls write
//! only places its `writes` names, and one machine serves each op.

use std::collections::{BTreeMap, BTreeSet};

use crate::codes::OpenCode;
use fair_names::cycle::said;
use fair_names::symbols::{Group as _, OpId, Routine};
use fair_sema::model::declared::{Declared, ReadFinding, kind};
use fair_sema::model::recursion::{Leads, LeadsTo, Recurring};
use fair_sema::term::ArgRelation;
use fair_types::codes::TypesCode;

use crate::check::Report;
use crate::ends::{self, Held};
use crate::finding::Found;
use crate::layer::Cx;
use crate::within::Subject;
use fair_base::{Cited, CitedText, DeclaredCode, NodePath};

/// What the routines check finds, each design name by its path.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Owed {
    /// A call of an effect or a made op inside the body of a law: a law
    /// states a fact, and the call is a step.
    Stepped { law: NodePath, callee: NodePath },
    /// A call an effect or a definition makes, by its `do` or its rules,
    /// that writes a place the caller's `writes` omits.
    Unframed {
        callee: NodePath,
        place: CitedText<Cited>,
    },
    /// A definition of a value, where its op writes: its definition is a
    /// frame.
    Valued { op: NodePath },
    /// A definition of a frame, where its op neither reads `this` nor
    /// writes: its definition is a value.
    Framed { op: NodePath },
    /// A frame that writes a place the op's `writes` omits.
    Outside {
        op: NodePath,
        place: CitedText<Cited>,
    },
    /// An op that several machines of one home could serve.
    Servers {
        op: NodePath,
        machines: Vec<NodePath>,
    },
    /// An effect that writes a var no step of its folder changes.
    Unwritable { var: NodePath },
    /// A call of a chain that comes back to its function with no parameter
    /// less than it was, or a test or a binder that runs a condition so.
    Recursion {
        of: CitedText<Cited>,
        /// The way it comes back by.
        circle: CitedText<Cited>,
    },
    /// A rule of an effect that states an after-value its `writes` omits.
    Writes { place: CitedText<Cited> },
    /// A rule of an effect that reads a place its `reads` and `writes` omit.
    Reads { place: CitedText<Cited> },
    /// An argument of a call that reads a place its effect's `reads` and `writes` omit.
    ReadsArg {
        callee: NodePath,
        place: CitedText<Cited>,
    },
    /// A call an effect makes that reads a place its `reads` and `writes` omit.
    ReadsCall {
        callee: NodePath,
        place: CitedText<Cited>,
    },
    /// A place an effect lists in `reads` that it does not read.
    UnusedRead { place: CitedText<Cited> },
    /// A rule that says a call happened which the `do` of its effect or
    /// definition does not make.
    Unlisted {
        of: CitedText<Cited>,
        callee: NodePath,
    },
}

impl Found for Owed {
    fn code(&self) -> &'static DeclaredCode {
        match self {
            Owed::Stepped { .. } => TypesCode::Law,
            Owed::Unframed { .. }
            | Owed::Valued { .. }
            | Owed::Framed { .. }
            | Owed::Outside { .. }
            | Owed::Unwritable { .. }
            | Owed::Writes { .. }
            | Owed::Reads { .. }
            | Owed::ReadsArg { .. }
            | Owed::ReadsCall { .. }
            | Owed::UnusedRead { .. } => TypesCode::Writes,
            Owed::Servers { .. } => TypesCode::Servers,
            Owed::Recursion { .. } => TypesCode::Recursion,
            Owed::Unlisted { .. } => TypesCode::Calls,
        }
        .declared()
    }
}

fair_base::words!(Owed: fair_deliver::FindingCites {
    Owed::Stepped { law, callee } => [
        "the law ", cite(law), " calls ", cite(callee),
        ", which a step makes: a law states a fact that holds in one state, so state it over values",
    ],
    Owed::Unframed { callee, place } => [
        "this call of ", cite(callee), " writes ", then(place),
        ", which the `writes` of its caller omits: a caller writes what each call it makes writes",
    ],
    Owed::Valued { op } => [
        cite(op),
        " writes the value that answers it, so its definition is a frame that names what it writes, and gives no value",
    ],
    Owed::Framed { op } => [
        cite(op),
        " neither reads `this` nor writes, so its definition gives a value after `=`, and has no frame",
    ],
    Owed::Outside { op, place } => [
        "this definition writes ", then(place), ", which the `writes` of ", cite(op),
        " omits: a definition writes only what its op writes",
    ],
    Owed::Servers { op, machines } => [
        cite(op), " could be served by each of ", each(machines, " and ", |machine| [cite(machine)]),
        ": give its rules to one machine",
    ],
    Owed::Unwritable { var } => [
        "this effect writes ", cite(var),
        ", which no step changes: an effect writes a field of its machine's instance, a var of its own folder, or a path under a parameter",
    ],
    Owed::Recursion { of, circle } => [
        then(of),
        " comes back to itself here with no parameter less than it was, so it need not end, ", then(circle),
        ": hand on a part of one, or a lesser number where its type has a least one",
    ],
    Owed::Writes { place } => [
        "this rule states what ", then(place), " holds after the effect, which its `writes` omits",
    ],
    Owed::Reads { place } => [
        "this rule reads ", then(place), ", which the effect's `reads` omits",
    ],
    Owed::ReadsArg { callee, place } => [
        "an argument of ", cite(callee), " reads ", then(place),
        ", which the effect's `reads` omits",
    ],
    Owed::ReadsCall { callee, place } => [
        "this call of ", cite(callee), " reads ", then(place),
        ", which the `reads` of its caller omits: a caller reads what each call it makes reads",
    ],
    Owed::UnusedRead { place } => [
        "this effect lists ", then(place), " in `reads`, which it does not read",
    ],
    Owed::Unlisted { of, callee } => [
        "this rule says that ", cite(callee), " was called, and the `do` of ", then(of),
        " does not call it: a rule only states, so list the call in the `do`, where it is made",
    ],
});

/// Each call a step makes inside the body of a law of the design.
fn stepped_laws(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for law in cx.declared_by_design::<kind::Fn>().filter(Declared::is_law) {
        let calls = Declared::<kind::CallableDecl>::from(law).written_calls();
        for (callee, at) in calls.into_iter().filter(|(callee, _)| callee.makes_step()) {
            let said = Owed::Stepped {
                law: law.path(),
                callee: callee.path(),
            };
            out.say((at, Subject::WHOLE), &said);
        }
    }
}

/// Each call an effect or a definition makes, through its `do` or a rule
/// under it, that writes a place its `writes` omits, so a frame read from
/// `writes` alone is whole. Returns each unframed primed place collected in
/// the same walk per rule. A call a rule reads and does not make, as under
/// a negation, and a write a call cannot place, as a bare call's write under
/// its input, raise nothing.
fn frames<'a>(
    cx: &'a Cx<'_>,
    out: &mut Report<'_, '_>,
) -> Vec<fair_sema::model::declared::PrimeOutsideFrame<'a>> {
    let mut primed = Vec::new();
    for doer in cx.declared::<kind::DoerDecl>() {
        let writes = doer.frame_writes();
        for call in writes.calls {
            let at = (call.line(), Subject::node(call.at()));
            for place in call.unframed() {
                let said = Owed::Unframed {
                    callee: call.callee().path(),
                    place: place.said(),
                };
                out.say(at.clone(), &said);
            }
        }
        primed.extend(writes.primed);
    }
    primed
}

/// Each effect with a `reads` list whose rules, call arguments, or calls read
/// a place neither `reads` nor `writes` covers, or whose `reads` lists a place
/// the effect does not read.
fn read_frames(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for effect in cx.declared::<kind::Effect>() {
        for finding in effect.frame_reads() {
            let (at, said) = match finding {
                ReadFinding::Rule { rule, place } => (
                    (rule, Subject::WHOLE),
                    Owed::Reads {
                        place: place.said(),
                    },
                ),
                ReadFinding::Argument {
                    line,
                    at,
                    callee,
                    place,
                } => (
                    (line, Subject::node(at)),
                    Owed::ReadsArg {
                        callee: callee.path(),
                        place: place.said(),
                    },
                ),
                ReadFinding::Call {
                    line,
                    at,
                    callee,
                    place,
                } => (
                    (line, Subject::node(at)),
                    Owed::ReadsCall {
                        callee: callee.path(),
                        place: place.said(),
                    },
                ),
                ReadFinding::Unused { effect, at, place } => (
                    (effect, Subject::node(at)),
                    Owed::UnusedRead {
                        place: place.said(),
                    },
                ),
            };
            out.say(at, &said);
        }
    }
}

/// Each call that a rule under an effect or a definition with a `do` says
/// happened, which no call of the list makes.
fn unlisted(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for doer in cx.declared::<kind::DoerDecl>() {
        for (rule, callee, at) in doer.unlisted_calls() {
            let definition = doer.any().as_kind::<kind::Answer>();
            let said = Owed::Unlisted {
                of: definition.map_or_else(
                    || CitedText::new().cite(doer.path()),
                    |one| Declared::<kind::CallableDecl>::from(one).said(),
                ),
                callee: callee.path(),
            };
            out.say((rule, Subject::node(at)), &said);
        }
    }
}

/// Each definition of the layer whose form its op's `writes` does not
/// allow: a value where the op writes, a frame where it writes nothing, or
/// a frame that writes outside what the op writes. A call through the
/// interface reads the op's `writes`, so a definition writes no more.
fn definitions(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for answer in cx.declared_by_design::<kind::Answer>() {
        let (Some(op), Some(node)) = (answer.op(), answer.at()) else {
            continue;
        };
        let Some(allowed) = op.writes() else {
            continue;
        };
        let at = (node, Subject::WHOLE);
        let valued = Declared::<kind::CallableDecl>::from(answer)
            .view()
            .is_some();
        let doer = Declared::<kind::DoerDecl>::from(answer);
        let framed = doer.view().is_some();
        if op.changes() && valued {
            out.say(at, &Owed::Valued { op: op.path() });
        } else if !op.made() && framed {
            out.say(at, &Owed::Framed { op: op.path() });
        } else if framed {
            let Some(places) = doer.callee().writes().places() else {
                continue;
            };
            for place in places {
                if allowed.frame(&place).kept() {
                    let said = Owed::Outside {
                        op: op.path(),
                        place: place.said(),
                    };
                    out.say(at.clone(), &said);
                }
            }
        }
    }
}

/// A function or an effect the design says nothing of.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Silent {
    /// A function with no definition, no contract and no `via observed`.
    Function { function: NodePath },
    /// An effect with no `reads`, `writes`, `do`, result, rule or attribute.
    Effect { effect: NodePath },
    /// An op of its interface a provision leaves unstated.
    Op {
        interface: NodePath,
        provision: NodePath,
        op: NodePath,
    },
    /// An interface that declares or includes no ops.
    Interface { interface: NodePath },
}

impl Found for Silent {
    fn code(&self) -> &'static DeclaredCode {
        OpenCode::Silent.declared()
    }
}

fair_base::words!(Silent: fair_deliver::FindingCites {
    Silent::Function { function } => [
        cite(function),
        " has no definition, no contract and no `via observed`, so a rule that reads it is not decided: state what it gives",
    ],
    Silent::Effect { effect } => [
        cite(effect),
        " states no reads, writes, calls, result, rule or attribute, so only its name says what it does: state what it does",
    ],
    Silent::Op { interface, provision, op } => [
        "the provision of ", cite(interface), " by ", cite(provision), " states no definition, rule or attribute of ",
        cite(op), ", so a call of it on such a value reads the op's rules alone: define it",
    ],
    Silent::Interface { interface } => [
        cite(interface),
        " declares no ops and includes no interface, so only its name says what it asks: declare its ops",
    ],
});

/// Each effect's or inherent op's write of a var of another folder.
fn unwritable(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for effect in cx.declared::<kind::Effect>() {
        let Some(node) = effect.at() else {
            continue;
        };
        let home = effect.module();
        for (var, at) in effect.written_vars() {
            if var.module() != home {
                let at = (node, Subject::node(at));
                out.say(at, &Owed::Unwritable { var: var.path() });
            }
        }
    }
    for method in cx.declared::<kind::Method>() {
        let Some(node) = method.at() else {
            continue;
        };
        let home = method.module();
        for (var, at) in method.written_vars() {
            if var.module() != home {
                let at = (node, Subject::node(at));
                out.say(at, &Owed::Unwritable { var: var.path() });
            }
        }
    }
}

/// Each function and effect of the layer the design says nothing of, a
/// check of the open kind: what it leaves open, not a fault of its types.
pub(crate) fn silent(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let observed_mark = cx.observed_mark();
    let below_mark = cx.roles().below_attr;
    // What a fact speaks of is not silent.
    let told = cx.model().stated_outside();
    for function in cx.declared::<kind::Fn>() {
        if function.carries(below_mark) || told.contains(&function.sym()) {
            continue;
        }
        let defined = Declared::<kind::CallableDecl>::from(function)
            .view()
            .is_some()
            && !function.is_unconstrained_free();
        let routine = Declared::<kind::RoutineDecl>::from(function);
        if !defined
            && !cx.model().reads_held(function.id())
            && !observed_mark.is_some_and(|mark| function.carries(mark))
            && !routine.has_nontrivial_rule()
        {
            let Some(node) = function.at() else {
                continue;
            };
            let function = function.path();
            out.say((node, Subject::WHOLE), &Silent::Function { function });
        }
    }
    for method in cx.declared::<kind::Method>() {
        if method.carries(below_mark) {
            continue;
        }
        let defined = Declared::<kind::CallableDecl>::from(method)
            .view()
            .is_some()
            && !method.is_unconstrained_free();
        let routine = Declared::<kind::RoutineDecl>::from(method);
        let stated = if method.is_framed() {
            method.frames() || method.attrs().next().is_some() || routine.has_nontrivial_rule()
        } else {
            defined
                || observed_mark.is_some_and(|mark| method.carries(mark))
                || routine.has_nontrivial_rule()
        };
        if !stated {
            let Some(node) = method.at() else {
                continue;
            };
            let function = method.path();
            out.say((node, Subject::WHOLE), &Silent::Function { function });
        }
    }
    for effect in cx.declared::<kind::Effect>() {
        let Some(gives) = effect.gives() else {
            continue;
        };
        let routine = Declared::<kind::RoutineDecl>::from(effect);
        if !effect.frames()
            && effect.attrs().next().is_none()
            && !gives
            && !routine.has_nontrivial_rule()
        {
            let Some(node) = effect.at() else {
                continue;
            };
            let effect = effect.path();
            out.say((node, Subject::WHOLE), &Silent::Effect { effect });
        }
    }
    for provision in cx.declared::<kind::Provision>() {
        silent_ops(provision, below_mark, out);
    }
    for interface in cx.declared::<kind::Interface>() {
        if interface.carries(below_mark) || interface.has_ops() {
            continue;
        }
        let Some(node) = interface.at() else {
            continue;
        };
        let interface = interface.path();
        out.say((node, Subject::WHOLE), &Silent::Interface { interface });
    }
}

/// Each op of the interface `provision` states that it leaves unstated:
/// one with no definition, or a definition with no body, rule or attribute.
fn silent_ops(
    provision: Declared<'_, kind::Provision>,
    below_mark: Declared<'_, kind::Record>,
    out: &mut Report<'_, '_>,
) {
    for (op, answer) in provision.ops() {
        if op.carries(below_mark) {
            continue;
        }
        let stated = answer.is_some_and(|answer| {
            (answer.states()
                && !Declared::<kind::CallableDecl>::from(answer).is_unconstrained_free())
                || answer.attrs().next().is_some()
                || Declared::<kind::RoutineDecl>::from(answer).has_nontrivial_rule()
        });
        if !stated {
            let Some(node) = answer.map_or_else(|| provision.at(), |one| one.at()) else {
                continue;
            };
            let said = Silent::Op {
                interface: op.above().map_or_else(|| op.path(), |above| above.path()),
                provision: (provision.above())
                    .map_or_else(|| provision.path(), |above| above.path()),
                op: op.path(),
            };
            out.say((node, Subject::WHOLE), &said);
        }
    }
}

/// Each function that calls itself, and each effect's rules.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    unwritable(cx, out);
    definitions(cx, out);
    let primed = frames(cx, out);
    read_frames(cx, out);
    unlisted(cx, out);
    stepped_laws(cx, out);

    for (op, machines) in cx.ambiguous_ops() {
        let Some(node) = op.at() else {
            continue;
        };
        let machines = machines.iter().map(Declared::path).collect();
        out.say(
            (node, Subject::WHOLE),
            &Owed::Servers {
                op: op.path(),
                machines,
            },
        );
    }
    check_recursions(cx, out);
    for prime in primed {
        let place = prime.place().said();
        out.say(
            (prime.rule(), Subject::node(prime.at())),
            &Owed::Writes { place },
        );
    }
}

/// A way from one body to another that may come back to it.
struct Way {
    from: Recurring,
    to: Recurring,
    leads: Leads,
}

impl Way {
    /// Whether an effect or a framed inherent op calls another by its name.
    fn is_by_effects(&self) -> bool {
        let steps = |of| {
            matches!(
                of,
                Recurring::Routine(Routine::Effect(_) | Routine::Method(_))
            )
        };
        let is_a_step = matches!(self.leads.to, LeadsTo::Called(callee) if callee.makes_step());
        is_a_step && steps(self.from) && steps(self.to)
    }
}

/// The bodies that a cycle of `calls`, each from one to another, passes
/// through or that lie between two cycles.
fn around_cycles(calls: impl Iterator<Item = (Recurring, Recurring)>) -> BTreeSet<Recurring> {
    let mut left: Vec<(Recurring, Recurring)> = calls.collect();
    loop {
        let callers: BTreeSet<Recurring> = left.iter().map(|(from, _)| *from).collect();
        let called: BTreeSet<Recurring> = left.iter().map(|(_, to)| *to).collect();
        let before = left.len();
        left.retain(|(from, to)| called.contains(from) && callers.contains(to));
        if left.len() == before {
            return callers;
        }
    }
}

/// Checks that the calls between functions, effects and definitions end, and what the
/// conditions of types run. A call of an op on a value of its interface leads to the
/// definition of each provider.
fn check_recursions(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let functions = (cx.declared::<kind::Fn>()).map(Declared::<kind::RoutineDecl>::from);
    let effects = (cx.declared_by_design::<kind::Effect>()).map(Declared::from);
    let answers = (cx.declared_by_design::<kind::Answer>()).map(Declared::from);
    let methods = (cx.declared_by_design::<kind::Method>()).map(Declared::from);
    let routines = functions.chain(effects).chain(answers).chain(methods);
    let routines: BTreeSet<Routine> = routines.map(|one| one.id()).collect();
    let mut provided: BTreeMap<OpId, Vec<Routine>> = BTreeMap::new();
    for answer in cx.declared_by_design::<kind::Answer>() {
        if let Some(op) = answer.op() {
            let of = Routine::Answer(answer.id());
            provided.entry(op.id()).or_default().push(of);
        }
    }
    let mut calls = Vec::new();
    let routines = routines.into_iter().map(Recurring::Routine);
    for from in routines.chain(cx.conditions().map(Recurring::Condition)) {
        for leads in cx.leads(from) {
            let to: Vec<Recurring> = match leads.to {
                LeadsTo::Asked(condition) => vec![Recurring::Condition(condition)],
                LeadsTo::Called(callee) => {
                    let to = match callee.of_any_provider() {
                        Some(op) => provided.get(&op).cloned().unwrap_or_default(),
                        None => Routine::of(callee.symbol()).into_iter().collect(),
                    };
                    to.into_iter().map(Recurring::Routine).collect()
                }
            };
            calls.extend(to.into_iter().map(|to| {
                let leads = leads.clone();
                Way { from, to, leads }
            }));
        }
    }
    // A cycle of effects alone is an error where the calls are read.
    let by_effects = calls.iter().filter(|one| one.is_by_effects());
    let by_effects = around_cycles(by_effects.map(|one| (one.from, one.to)));
    calls.retain(|one| {
        !(one.is_by_effects() && by_effects.contains(&one.from) && by_effects.contains(&one.to))
    });
    let (ats, calls): (Vec<_>, Vec<_>) = (calls.into_iter())
        .map(|one| {
            let (from, to) = (one.from, one.to);
            let held = |((from, at), how)| {
                let held = match how {
                    ArgRelation::Equal => Held::Same,
                    ArgRelation::Strict => Held::Less,
                    ArgRelation::Below if cx.keeps_above(to, at) => Held::Less,
                    ArgRelation::Below => return None,
                };
                Some(((from, at), held))
            };
            let hands_on = one.leads.hands_on.into_iter().filter_map(held).collect();
            (one.leads.at, ends::Call { from, to, hands_on })
        })
        .unzip();
    let symbols = cx.signed().names().symbols();
    let endless = ends::endless(&calls);
    for &at in &endless {
        let of = match calls[at].from {
            Recurring::Routine(of) => cx.handle::<kind::RoutineDecl>(of).said(),
            Recurring::Condition(of) => CitedText::new()
                .text("the condition of ")
                .cite(symbols.path(of)),
        };
        let circle = said(&ends::circle(&calls, &endless, at), symbols);
        out.say((ats[at], Subject::WHOLE), &Owed::Recursion { of, circle });
    }
}
