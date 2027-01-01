//! What one value the session asks a domain for stands for: read of its
//! root through these fields exactly. Within one goal, two reads of one
//! thing are one value. Its fields are never cut as a [`Place`]'s are,
//! since `a.next` and `a.next.next` are two values.

use std::rc::Rc;

use fair_base::{Cited, CitedText};
use fair_syntax::NodeRef;

use crate::moment::Moment;
use fair_names::symbols::forms::FormLocal;
use fair_names::symbols::{ConstId, FieldId, Group as _, OpId, Sym, Symbols, VarId};
use fair_sema::model::machine::Event;
use fair_sema::model::place::{Part, Place, Root, said_through};
use fair_terms::Passed;

/// The run a body is read in. A body a step reads more than once names a
/// call of its own in each run, though its node is one.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(super) enum Run {
    /// The step's own, or the goal's.
    Step,
    /// A receiver hop stage (`1..`) in a settled chain of steps.
    Stage(u16),
    /// The body or the rules of what a call calls, as that call reads them.
    Of(Rc<Site>),
    /// The body of a binder that lists its members, as the run around the
    /// binder reads it of the tuple at these places of the members listed.
    Members(Rc<(Run, Box<[usize]>)>),
}

impl Run {
    /// The run of the whole body, where this is of a member of a binder in it.
    pub(super) fn body(&self) -> &Run {
        match self {
            Run::Members(of) => of.0.body(),
            Run::Step | Run::Stage(_) | Run::Of(_) => self,
        }
    }

    /// Whether it is `body` or a run that a call made in `body` leads to.
    pub(super) fn is_within(&self, body: &Run) -> bool {
        self == body
            || match self {
                Run::Step | Run::Stage(_) => false,
                Run::Of(site) => site.run.is_within(body),
                Run::Members(of) => of.0.is_within(body),
            }
    }
}

/// One call a body names, in one run of the body: its node there. Whether
/// the step makes it and what it gives are its own.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(super) struct Site {
    pub(super) run: Run,
    pub(super) at: NodeRef,
}

impl Site {
    /// What the call gives, an atom of its own.
    pub(super) fn result(&self) -> Atom {
        Atom::of(AtomOf::Result(self.clone()))
    }
}

/// What an atom's value is read of.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(super) enum AtomOf {
    /// A local of a body the goal reads that nothing in the goal binds,
    /// by its symbol.
    Local(Sym),
    /// A const whose value the check does not compute: a choice of the
    /// design, with what bounds it assumed.
    Const(ConstId),
    /// What the root of a place holds at a moment of the step, which is
    /// one value whichever body reads it.
    Held(Root, Moment),
    /// What the event a step takes carries: a variant's payload.
    Event(Event),
    /// The `0`-based input parameter carried by an op served by a step.
    OpArg(OpId, usize),
    /// An arbitrary argument supplied for a parameter omitted by a bare call.
    CallArg(Site, Passed),
    /// A value the design leaves undecided, by the node of its term.
    Undecided(NodeRef),
    /// What an operator over the states of a run gives, by the node of
    /// its term: any value of its type at one state.
    Temporal(NodeRef),
    /// That the step makes the call a rule of a call it makes names: the
    /// rule's world may have it made or not.
    Made(Site),
    /// What the call the step makes gives: an effect's result or an op's
    /// answer.
    Result(Site),
    /// What the step that serves the op answers it.
    Answer(OpId),
    /// Which of its events a step that takes several takes.
    Taken,
    /// Where the call at the second site stands among those made with the same
    /// arguments, by which a read of what one gave is of the first: the goal's
    /// reads, or those of the arguments of the call at the first site.
    Rank(Option<Site>, Site),
}

impl AtomOf {
    /// Whether it is what a call gives: its result, or the answer to an op.
    pub(super) const fn is_given(&self) -> bool {
        matches!(self, AtomOf::Result(_) | AtomOf::Answer(_))
    }
}

/// One value, read of its root through its parts (fields or held reads).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(super) struct Atom {
    pub(super) root: AtomOf,
    pub(super) parts: Box<[Part]>,
}

impl Atom {
    /// The value `root` stands for itself.
    pub(super) fn of(root: AtomOf) -> Atom {
        Atom {
            root,
            parts: Box::new([]),
        }
    }

    /// What `place` holds at `moment`.
    pub(super) fn held(place: &Place, moment: Moment) -> Atom {
        Atom {
            root: AtomOf::Held(place.root(), moment),
            parts: place.path().into(),
        }
    }

    /// Its part `part`.
    pub(super) fn with(&self, part: Part) -> Atom {
        self.under(&[part])
    }

    /// Its field `field`.
    pub(super) fn with_field(&self, field: FieldId) -> Atom {
        self.with(Part::Field(field))
    }

    /// Its parts `path`, in turn.
    pub(super) fn under(&self, path: &[Part]) -> Atom {
        let parts: Vec<Part> = self.parts.iter().chain(path).copied().collect();
        Atom {
            root: self.root.clone(),
            parts: parts.into(),
        }
    }

    /// Its field steps `fields`, in turn.
    pub(super) fn under_fields(&self, fields: &[FieldId]) -> Atom {
        let parts: Vec<Part> = self
            .parts
            .iter()
            .copied()
            .chain(fields.iter().copied().map(Part::Field))
            .collect();
        Atom {
            root: self.root.clone(),
            parts: parts.into(),
        }
    }

    /// The declaration it is a value of, where it is one: the last part it is read
    /// through, else the local, parameter or const it is.
    pub(super) fn origin(&self) -> Option<Sym> {
        if let Some(part) = self.parts.last() {
            return Some(part.symbol());
        }
        match self.root {
            AtomOf::Local(sym) => Some(sym),
            AtomOf::CallArg(_, Passed::Param(param)) => Some(param.symbol()),
            AtomOf::Const(id) => Some(id.symbol()),
            AtomOf::Held(..)
            | AtomOf::Event(_)
            | AtomOf::OpArg(..)
            | AtomOf::CallArg(_, Passed::Answering | Passed::Input(_))
            | AtomOf::Undecided(_)
            | AtomOf::Temporal(_)
            | AtomOf::Made(_)
            | AtomOf::Result(_)
            | AtomOf::Answer(_)
            | AtomOf::Taken
            | AtomOf::Rank(..) => None,
        }
    }

    /// The atom it is a part of, with that part.
    pub(super) fn parent(&self) -> Option<(Atom, Part)> {
        let (part, rest) = self.parts.split_last()?;
        let parent = Atom {
            root: self.root.clone(),
            parts: rest.into(),
        };
        Some((parent, *part))
    }

    /// The root and moment of a place's atom, none for any other.
    pub(super) const fn held_at(&self) -> Option<(Root, Moment)> {
        match self.root {
            AtomOf::Held(root, moment) => Some((root, moment)),
            AtomOf::Local(_)
            | AtomOf::Const(_)
            | AtomOf::Event(_)
            | AtomOf::OpArg(..)
            | AtomOf::CallArg(..)
            | AtomOf::Undecided(_)
            | AtomOf::Temporal(..)
            | AtomOf::Made(..)
            | AtomOf::Result(..)
            | AtomOf::Answer(_)
            | AtomOf::Taken
            | AtomOf::Rank(..) => None,
        }
    }

    /// The place it stands for at its moment, none for any other atom.
    pub(super) fn place(&self) -> Option<Place> {
        let (root, _) = self.held_at()?;
        Some(Place::at(root, &self.parts))
    }

    /// Whether this atom reads `place`, a part under it, or an enclosing
    /// record/thing that contains it, at any moment.
    pub(super) fn overlaps_place(&self, place: &Place) -> bool {
        let Some((root, _)) = self.held_at() else {
            return false;
        };
        if root != place.root() {
            return false;
        }
        let path = place.path();
        self.parts.starts_with(path) || path.starts_with(&self.parts)
    }

    /// What the same place holds at `moment`, where the atom is a place's:
    /// any other atom is itself.
    pub(super) fn at(&self, moment: Moment) -> Atom {
        let root = match &self.root {
            AtomOf::Held(root, _) => AtomOf::Held(*root, moment),
            other => other.clone(),
        };
        Atom {
            root,
            parts: self.parts.clone(),
        }
    }

    /// Whether nothing the goal states decides it: a whole input, or a
    /// choice of the design.
    pub(super) fn is_free(&self) -> bool {
        self.parts.is_empty()
            && matches!(
                self.root,
                AtomOf::Local(_) | AtomOf::Const(_) | AtomOf::OpArg(..) | AtomOf::CallArg(..)
            )
    }

    /// Whether it is a whole value that `event` brings: what a variant carries, or an
    /// input of an op.
    pub(super) fn is_brought_by(&self, event: Event) -> bool {
        let by = match self.root {
            AtomOf::Event(by) => Some(by),
            AtomOf::OpArg(op, _) => Some(Event::Op(op)),
            _ => None,
        };
        self.parts.is_empty() && by == Some(event)
    }

    /// Whether it is what a place holds once a call of the step wrote it.
    pub(super) fn is_written(&self) -> bool {
        self.held_at()
            .is_some_and(|(_, moment)| !moment.is_before())
    }

    /// Whether it is an input of the step a goal is asked across: what a
    /// place holds before it, what its event carries, which event it
    /// takes, a const or a value the design leaves undecided, rather than
    /// what the step's calls give. What `now` holds is an input at any
    /// moment.
    pub(super) fn is_input(&self, now: VarId) -> bool {
        match self.root {
            AtomOf::Held(root, moment) => moment.is_before() || root.is_var(now),
            AtomOf::Local(_)
            | AtomOf::Const(_)
            | AtomOf::Event(_)
            | AtomOf::OpArg(..)
            | AtomOf::CallArg(..)
            | AtomOf::Undecided(_)
            | AtomOf::Temporal(..)
            | AtomOf::Taken
            | AtomOf::Rank(..) => true,
            AtomOf::Made(..) | AtomOf::Result(..) | AtomOf::Answer(_) => false,
        }
    }

    /// What it stands for in a witness, each design name cited: its root
    /// and the parts read of it, as a place says them, then the mark of
    /// its moment.
    pub(super) fn shown(&self, symbols: &Symbols) -> CitedText<Cited> {
        if let AtomOf::Held(root, moment) = self.root {
            return root
                .said_parts(&self.parts, symbols)
                .text(&moment.to_string());
        }
        let of = CitedText::new();
        let root = match self.root {
            AtomOf::Held(..) => of,
            AtomOf::Local(local) => of.cite(symbols.path(local)),
            AtomOf::Const(of_const) => of.cite(symbols.path(of_const.symbol())),
            AtomOf::Event(event) => match event {
                Event::Variant(variant) => of.cite(symbols.path(variant.symbol())),
                Event::Op(_) => of.text(FormLocal::Input(0).into()),
            },
            AtomOf::OpArg(_, 0) | AtomOf::CallArg(_, Passed::Input(0)) => {
                of.text(FormLocal::Input(0).into())
            }
            AtomOf::OpArg(_, index) | AtomOf::CallArg(_, Passed::Input(index)) => {
                of.text(&format!("input#{index}"))
            }
            AtomOf::CallArg(_, Passed::Param(param)) => of.cite(symbols.path(param.symbol())),
            AtomOf::CallArg(_, Passed::Answering) => of.text(FormLocal::This.into()),
            AtomOf::Undecided(_) | AtomOf::Temporal(..) => of.text("?"),
            AtomOf::Made(..) => of.text("made"),
            AtomOf::Result(..) => of.text(FormLocal::Result.into()),
            AtomOf::Answer(_) => of.text(FormLocal::Answer.into()),
            AtomOf::Taken => of.text("the event taken"),
            AtomOf::Rank(..) => of.text("which call is read"),
        };
        let parts = self.parts.iter().map(|part| part.symbol());
        said_through(root, parts, symbols)
    }
}
