//! The attributes check: each attribute against what its type's
//! `via attr` allows, the attribute types in effect on each node against
//! each other, and each value a node's own attribute gives against the
//! one it inherits, which the prover decides.

use crate::codes::AttrsCode;

use crate::check::Report;
use crate::finding::Found;
use crate::layer::Cx;
use crate::oblige::{About, Asked, Describes, Narrows};
use crate::within::Subject;
use fair_base::{Cited, CitedText, DeclaredCode, NodePath};
use fair_names::language::OwnEnum as _;
use fair_sema::model::applied::AttrMisuse;
use fair_sema::model::declared::{Any, Misanswered, Misnamed, kind};
use fair_sema::model::lines::AttrRef;

/// What the attributes check finds, each design name by its path. Every
/// fault of an attribute is an error.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Fault {
    /// A record after `via` that carries no `via attr`.
    NoType { record: NodePath },
    /// An attribute on a node of a kind its type's `on` does not list.
    Place {
        record: NodePath,
        on: CitedText<Cited>,
        allowed: Vec<&'static str>,
    },
    /// An attribute of a type that is not repeatable, written again on
    /// one node.
    Repeated { record: NodePath },
    /// An attribute of a type that the other's `conflicts` names.
    Conflicts {
        record: NodePath,
        with: NodePath,
        from: CitedText<Cited>,
    },
    /// A field of an attribute type in effect that no attribute of it
    /// gives and that has no default.
    Missing { record: NodePath, field: NodePath },
    /// A rule `via holds_by` names that shows nothing of what carries it.
    NoReason { rule: NodePath, why: Misnamed },
    /// A `via met_by` that states no answer of what carries it.
    NoAnswer { of: NodePath, why: Misanswered },
    /// A `via ends_by` whose number shows of no call that the calls end.
    NoCount {
        of: CitedText<Cited>,
        why: Miscounted,
    },
}

/// Why the number a `via ends_by` states shows of no call that the calls end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Miscounted {
    /// The calls back to what carries it, if any, are seen to end without it.
    Unneeded,
    /// It calls one of the functions that it is to show the end of.
    OfItself,
    /// A `do` list makes the calls of what carries it.
    OfSteps,
    /// What carries it is an interface's op, which each type that provides the interface
    /// defines for itself.
    OfAnInterface,
}

impl Found for Fault {
    fn code(&self) -> &'static DeclaredCode {
        match self {
            Fault::NoType { .. } => AttrsCode::NoType,
            Fault::Place { .. } => AttrsCode::Place,
            Fault::Repeated { .. } => AttrsCode::Repeated,
            Fault::Conflicts { .. } => AttrsCode::Conflicts,
            Fault::Missing { .. } => AttrsCode::Missing,
            Fault::NoReason { .. } => AttrsCode::NoReason,
            Fault::NoAnswer { .. } => AttrsCode::NoAnswer,
            Fault::NoCount { .. } => AttrsCode::NoCount,
        }
        .declared()
    }
}

fair_base::words!(Fault: fair_deliver::FindingCites {
    Fault::NoType { record } => [cite(record), " is no attribute type: it carries no `via attr`"],
    Fault::Place { record, on, allowed } => [
        "via ", cite(record), " may stand on ", each(allowed, ", ", |kind| [text(kind)]),
        ", not on ", then(on),
    ],
    Fault::Repeated { record } => ["via ", cite(record), " is written twice here, and it is not repeatable"],
    Fault::Conflicts { record, with, from } => [
        "via ", cite(record), " conflicts with via ", cite(with), " from ", then(from),
    ],
    Fault::Missing { record, field } => [
        "via ", cite(record), " in effect here gives ", cite(field), " no value, and it has no default",
    ],
    Fault::NoReason { rule, why } => ["`via holds_by` cannot name ", cite(rule), " here: ", text(shows_nothing(*why))],
    Fault::NoAnswer { of, why } => ["`via met_by` states no answer of ", cite(of), ": ", text(answers_nothing(*why))],
    Fault::NoCount { of, why } => ["`via ends_by` shows no call of ", then(of), " to end: ", text(counts_nothing(*why))],
});

/// Why a number so stated shows no end, and what to write.
const fn counts_nothing(why: Miscounted) -> &'static str {
    match why {
        Miscounted::Unneeded => {
            "no call comes back to it, or each that does is seen to end without a number: remove it"
        }
        Miscounted::OfItself => {
            "the number calls a function that comes back to it, and so assumes the end it is to show: write one that does not"
        }
        Miscounted::OfSteps => {
            "its `do` list makes its calls, and a number is asked only of the calls that a value makes: remove it"
        }
        Miscounted::OfAnInterface => {
            "each type that provides the interface gives its own value: state the number on the definition of the op, in the type that needs it"
        }
    }
}

/// Why an answer so stated is none, and what to write.
const fn answers_nothing(why: Misanswered) -> &'static str {
    match why {
        Misanswered::Given => "its body gives its value: remove one of the two",
        Misanswered::Unstated => {
            "nothing is stated of what it gives, so any value would do: state its contract"
        }
        Misanswered::OfItself => {
            "the answer rests on it, by a call of it or by what is stated of a function the answer calls, and so assumes what it is to show: write one that does not"
        }
        Misanswered::OfAnInterface => {
            "each type that provides the interface gives its own value: state the answer on the definition of the op, in the type that needs it"
        }
    }
}

/// Why a rule so named shows nothing, and what to write.
const fn shows_nothing(why: Misnamed) -> &'static str {
    match why {
        Misnamed::OnAPromise => {
            "this rule is what every type that provides the interface promises, and each keeps it in its own way: name the rule under the definition of the op, in the type that needs it"
        }
        Misnamed::NotMust => "it is no `must` rule, so it may be false",
        Misnamed::OfNoCall => {
            "it is under no function that gives a value, so it says nothing of a call: state it under the function it is about"
        }
        Misnamed::OfTheSameResult => {
            "it is under the same function, and a named rule says what a call gives: this one reads no call of the function, only its `result`, so state both in one rule, or name rules of the functions its body calls"
        }
        Misnamed::ByAPromise => {
            "it rests on what an op of an interface promises, which each provider still has to show: name a rule that reads no op of an interface, itself or through the function it is under"
        }
        Misnamed::ByAPromiseOnThis => {
            "it rests on what an op of an interface promises, and a definition of that op reads this, so neither shows the other: name a rule that reads no such op"
        }
        Misnamed::RestsOnThis => "it rests on this, so neither shows the other",
    }
}

/// Each attribute where it stands, and each node's attribute types
/// together.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for written in cx.written() {
        let at = (written.at(), Subject::WHOLE);
        let ty = written.record();
        let record = ty.path();
        let fault = written.misuse().map(|misuse| match misuse {
            AttrMisuse::NotAttr => Fault::NoType { record },
            AttrMisuse::Misplaced { allowed } => Fault::Place {
                record,
                on: written.on_said(),
                allowed: allowed.iter().map(|kind| kind.word()).collect(),
            },
        });
        if let Some(fault) = fault {
            out.say(at, &fault);
        }
    }
    for of in cx.model().declared_by_design::<Any>() {
        let Some(at) = of.at() else {
            continue;
        };
        for (rule, why) in of.misnamed() {
            let rule = rule.path();
            out.say((at, Subject::WHOLE), &Fault::NoReason { rule, why });
        }
    }
    for of in cx.model().declared_by_design::<kind::CallableDecl>() {
        if let Some((mark, why)) = of.misanswered() {
            let of = of.path();
            out.say((mark.at(), Subject::WHOLE), &Fault::NoAnswer { of, why });
        }
    }
    for op in cx.model().declared_by_design::<kind::Op>() {
        for mark in op.attrs().filter(AttrRef::states_an_answer) {
            let (of, why) = (op.path(), Misanswered::OfAnInterface);
            out.say((mark.at(), Subject::WHOLE), &Fault::NoAnswer { of, why });
        }
        for mark in op.attrs().filter(AttrRef::states_a_count) {
            let of = CitedText::new().cite(op.path());
            let why = Miscounted::OfAnInterface;
            out.say((mark.at(), Subject::WHOLE), &Fault::NoCount { of, why });
        }
    }
    for attr in cx.repeated_attrs() {
        out.say(
            (attr.at(), Subject::WHOLE),
            &Fault::Repeated {
                record: attr.record().path(),
            },
        );
    }
    for (at, with, from) in cx.attr_conflicts() {
        let fault = Fault::Conflicts {
            record: at.record().path(),
            with: with.path(),
            from: from.on_said(),
        };
        out.say((at.at(), Subject::declared(with)), &fault);
    }
    for (attr, field) in cx.missing_attr_fields() {
        out.say(
            (attr.at(), Subject::declared(field)),
            &Fault::Missing {
                record: attr.record().path(),
                field: field.path(),
            },
        );
    }
}

/// Each node's own values against those it inherits.
pub(crate) fn ask<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    let model = cx.model();
    for record in model.attr_types() {
        let Some((mark, _)) = record.via() else {
            continue;
        };
        let about = About {
            node: mark,
            subject: Subject::WHOLE,
        };
        out.oblige(about, Describes { record }, AttrsCode::Undecided);
    }
    for narrowing in model.narrowings() {
        let about = About {
            node: narrowing.at(),
            subject: Subject::declared(narrowing.field()),
        };
        out.oblige(about, Narrows { narrowing }, AttrsCode::Widens);
    }
}
