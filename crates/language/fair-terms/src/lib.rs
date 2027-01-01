//! Core terms: one body's terms, locals, patterns and obligations as
//! versioned forms, the builder that makes and finishes them, pattern
//! coverage, obligation and coverage words, and the computed operations std marks.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

use fair_lang_base::{Diagnosed, Leaf};
use fair_lang_derive::Role;
use fair_names::symbols::Symbols;
use fair_syntax::NodeRef;
use fair_types::kind::{Base, TyForm, TyId, Types, kinds};
use fair_value::{EvalValue, Evaluated, NoValue};

mod anti_theatre;
mod build;
mod called;
mod cover;
mod forms;
mod handles;
mod ops;
#[cfg(any(test, feature = "fixture"))]
mod shown;

pub use build::{AskHow, Build, BuiltBody, BuiltRef, Roots};
pub use called::{Callee, CalleeSig, GaveMiss, Passed, Provided, ReadBy, StepMade};
pub use cover::{Cover, Uncovered};
pub use forms::{
    ArithRule, Arm, Arose, Atom, Binder, Building, Built, BuiltLocal, BuiltPat, CarryBuild, Cond,
    Constructed, Domain, Fact, FieldSource, Form, FormBound, HoleLimit, Kept, LocalBinding,
    LocalId, MemberIn, Moment, NumberLit, Operation, Pat, PatId, PatNum, Place, PlaceRoot, RangeOf,
    TermId, Test, TypeArg, Undecided, Version, Viewed, Written,
};
pub use handles::{
    ArgRelation, Becomes, BodyRead, CallRef, ExpandDomain, HandsOn, KnownDomain, LawHead, Lists,
    LocalRef, LookupCall, LookupKey, Owed, PatRef, PlaceRef, PureBodyDeps, QuantifiedType, Reads,
    ReadsAll, RecursionCall, Rooted, RunClaim, TermRef, Terms, Threshold, Walks, expand_domain,
};
pub use ops::{Arith, Binding, Keyed, Logic, Modal, Ordered, SetMade, TemporalOp, Timed};

/// How much of a run a rule's term reads, least first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub enum ReadDepth {
    /// One state.
    State,
    /// What a step leaves: a primed place, or whether the step makes a call.
    Step,
    /// States before or after the step: an operator over a run's states.
    Run,
}

impl ReadDepth {
    /// Whether it reads one state alone: no primed place, no call a step
    /// makes and no operator over a run.
    #[must_use]
    pub const fn one_state(self) -> bool {
        match self {
            ReadDepth::State => true,
            ReadDepth::Step | ReadDepth::Run => false,
        }
    }

    /// Whether it reads a run beyond one step, decided for each: the
    /// progress check's.
    #[must_use]
    pub const fn over_run(self) -> bool {
        match self {
            ReadDepth::Run => true,
            ReadDepth::State | ReadDepth::Step => false,
        }
    }
}

/// The natives std's core computes, one row each, in std's order: its
/// form and the method of [`EvalValue`] that computes it, which is also the
/// domain's method that is its theory, with its arguments, and `symbols`
/// where it reads the design's, or `typed` where it reads the type of its
/// value.
#[macro_export]
macro_rules! with_computations {
    ($then:ident) => {
        $then! {
            /// The count of a text's characters or a collection's elements.
            Length => length(of);
            /// Whether the folder of one declared value sees a node: a
            /// folder, one of its own folder's, or one marked `pub`.
            Sees => sees(by, node) symbols;
            /// The first element of a list.
            First => first(list);
            /// The place of a value in a list.
            Index => index(list, of);
            /// The first elements of a list.
            Take => take(list, n);
            /// A list without its first elements.
            Drop => drop(list, n);
            /// The element of a list at a place.
            Nth => nth(list, n);
            /// A list with a value put at a place.
            InsertAt => insert_at(list, n, v);
            /// A list with a value in place of another.
            ReplaceAt => replace_at(list, n, v);
            /// The elements of each list of a list, in order.
            Flatten => flatten(lists);
            /// Position-by-position pairs from two lists up to the shorter length.
            Zip => zip(a, b);
            /// A text cut at its first separator.
            SplitOnce => split_once(text, by);
            /// The parts of a text between each place of a separator.
            Split => split(text, by);
            /// Whether a text starts with another.
            StartsWith => starts_with(text, of);
            /// Whether a path is another or lies below it.
            Under => under(path, of);
            /// A path as a text.
            PathText => path_text(path);
            /// The count of a text's lines.
            Lines => lines(text);
            /// The lines of a text.
            SplitLines => split_lines(text);
            /// A text without the whitespace at its ends.
            Trim => trim(text);
            /// The paragraphs of a text.
            Paragraphs => paragraphs(text);
            /// Whether a path is absolute.
            Absolute => absolute(path);
            /// Whether a path is relative with only plain steps.
            Plain => plain(path);
            /// A path without its last step.
            Parent => parent(path);
            /// The extension of a path's last step.
            Extension => extension(path);
            /// The last step of a path.
            BaseName => base_name(path);
            /// The last step of a path without its extension.
            Stem => stem(path);
            /// A path read from another.
            JoinPath => join_path(path, more);
            /// A number without its sign.
            Abs => abs(n);
            /// The value a map holds under a key.
            Lookup => lookup(map, key);
            /// The keys of a map.
            Keys => keys(map);
            /// The values of a map, in the order of their keys.
            Values => values(map);
            /// The `(key, value)` pairs of a map as a set.
            Entries => entries(map);
            /// The members of a list, each once.
            SetOf => set_of(list);
            /// A list with each member once, in its first place.
            Dedupe => dedupe(list);
            /// A list, then the members of another it lacks.
            OrderedUnion => ordered_union(a, b);
            /// A value a set does not hold.
            Fresh => fresh_name(among) typed;
            /// The members of every set of a set.
            UnionAll => union_all(of);
            /// The first characters of a text.
            Head => head(text, n);
            /// The last characters of a text.
            Tail => tail(text, n);
            /// Whether a text ends with another.
            EndsWith => ends_with(text, of);
            /// Whether a text holds another.
            Contains => contains(text, of);
            /// A text without the whitespace at its end.
            TrimEnd => trim_end(text);
            /// A text with its capital letters in their small form.
            Lower => lower(text);
            /// The runs of a text that whitespace parts.
            Words => words(text);
            /// The characters of a text, each as a one-character text.
            Chars => chars(text);
            /// An int in base ten.
            Decimal => decimal(n);
            /// The number a text writes in base ten.
            ParseDecimal => parse_decimal(text);
            /// The middle element of a list in order.
            Median => median(list);
        }
    };
}

/// A native's call of the method of [`EvalValue`] that owns its meaning,
/// with what it reads of the design or of the type of its value.
macro_rules! computed_call {
    (($symbols:ident, $of:ident, $at:ident) $first:ident . $method:ident ($($rest:ident),*) symbols) => {
        $first.$method($($rest,)* $symbols, $at)
    };
    (($symbols:ident, $of:ident, $at:ident) $first:ident . $method:ident ($($rest:ident),*) typed) => {
        $first.$method($($rest,)* $of.0, $of.1, $at)
    };
    (($symbols:ident, $of:ident, $at:ident) $first:ident . $method:ident ($($rest:ident),*)) => {
        $first.$method($($rest,)* $at)
    };
}

/// Whether the row of a computed operation says that it reads what the first word names.
macro_rules! computed_reads {
    (symbols symbols) => {
        true
    };
    (typed typed) => {
        true
    };
    ($of:ident $($reads:ident)?) => {
        false
    };
}

/// The forms of the computed operations and their known evaluation, from
/// the table's rows.
macro_rules! computations {
    ($(
        $(#[$doc:meta])*
        $variant:ident => $method:ident ($first:ident $(, $rest:ident)*) $($reads:ident)?;
    )*) => {
/// A function of std the checker computes the value of, at known arguments
/// by its value method and in a domain by its theory. Each row's word is the
/// mark of the function in std.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf, Role)]
#[role(fn)]
pub enum Op {
    $( $(#[$doc])* $variant, )*
}

impl Op {
    /// Whether this operation reads the design's symbols, decided per operation.
    #[must_use]
    pub const fn reads_design(self) -> bool {
        match self {
            $( Op::$variant => computed_reads!(symbols $($reads)?), )*
        }
    }

    /// Whether this operation reads the type of its value, decided per operation.
    #[must_use]
    pub const fn reads_type(self) -> bool {
        match self {
            $( Op::$variant => computed_reads!(typed $($reads)?), )*
        }
    }

    /// Whether it is computed where its value is of the type `of` of `types`. One that reads
    /// that type is so at a base type of numbers or characters alone, which says no more.
    #[must_use]
    pub fn computes_at(self, types: &Types, of: TyId) -> bool {
        let base = || match types.kind(of) {
            TyForm::Base(kinds::BaseOf(base)) => Some(*base),
            _ => None,
        };
        !self.reads_type() || matches!(base(), Some(Base::Num(_) | Base::Chars(_)))
    }

    /// The native's value at the known `args`, of the type `of` of `types`, called at `at`.
    ///
    /// # Errors
    /// The native has no value at `args`, or `args` are not its arguments.
    pub fn value(
        self,
        args: &[EvalValue],
        symbols: &Symbols,
        of: (&Types, TyId),
        at: NodeRef,
    ) -> Evaluated {
        match self {
            $( Op::$variant => {
                let [$first, $($rest),*] = args else {
                    return Err(NoValue::Outside(at));
                };
                computed_call!((symbols, of, at) $first . $method ($($rest),*) $($reads)?)
            } )*
        }
    }
}
    };
}

with_computations!(computations);
