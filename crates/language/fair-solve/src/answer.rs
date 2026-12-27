//! What a question comes back as: proved, refuted with a model, or halted:
//! withheld at a limit, or faulted.

use std::fmt;

use fair_base::{Is, OutOfRange};

/// What a step of exact arithmetic gives.
pub(crate) type Checked<T> = Result<T, OutOfRange>;

/// The answer to "does the goal hold wherever the facts do". Its two
/// readers, fair-prove's scope questions and its timeline, each act on
/// every variant, so it stays an enum.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Answer<M> {
    /// It holds. The assumptions at these places of what was given
    /// sufficed.
    Proved(Vec<usize>),
    /// It fails in the model. Every assumption evaluates to true
    /// in the model and the goal to false.
    Refuted(M),
    /// Neither was shown.
    Unanswered(Unanswered),
}

/// Why the solver gives no answer, or no value of a term in a model: it
/// withheld it at a limit, or it faulted. Its one reader, the caller's
/// verdict, takes each variant its own way, so it stays an enum.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Unanswered {
    /// A limit or a property of the question withheld it.
    Withheld(Unknown),
    /// The solver's own fault.
    Faulted(Defect),
}

impl From<Unknown> for Unanswered {
    fn from(why: Unknown) -> Unanswered {
        Unanswered::Withheld(why)
    }
}

impl From<Defect> for Unanswered {
    fn from(why: Defect) -> Unanswered {
        Unanswered::Faulted(why)
    }
}

impl From<OutOfRange> for Unanswered {
    fn from(why: OutOfRange) -> Unanswered {
        Unanswered::Withheld(why.into())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Is)]
#[is(on = Unknown)]
pub(crate) enum Withheld {
    /// Each model found gave a product of two unknowns a value that is not
    /// the product of theirs, through the rounds one question may take.
    #[is(built = "pub(crate)")]
    Nonlinear,
    /// A limit was hit before an answer.
    #[is(built = "pub(crate)")]
    Limit(Limit),
    /// Each model found gave an application of this function a value other
    /// than the one the caller computes, through the rounds of computed
    /// values one question may take.
    #[is(built = "pub(crate)")]
    Unsettled(Unsettled),
    /// A model's rows read each other in a circle: read again over the
    /// whole table, they came back to a table read before, so they never
    /// settle.
    #[is(built = "pub(crate)")]
    Circular,
}

/// Why a question has no answer: a limit or a property of the question,
/// never a fault. Shown through its `Display`.
#[derive(Clone, Copy, Hash, Debug)]
pub struct Unknown(pub(crate) Withheld);

impl Unknown {
    /// The work one question may take ran out.
    pub const OUT_OF_WORK: Unknown = Unknown::limit(Limit::Search);

    /// Whether this answer was withheld because computed values of `f` did not settle.
    #[must_use]
    pub fn was_unsettled<R>(&self, f: &crate::FnSym<'_, R>) -> bool {
        matches!(self.0, Withheld::Unsettled(by) if f.at == by.0)
    }

    /// Whether this answer was withheld because the search work budget ran out.
    #[must_use]
    pub const fn is_search_limit(&self) -> bool {
        matches!(self.0, Withheld::Limit(Limit::Search))
    }
}

impl Unanswered {
    /// Whether the laws' bound on instances withheld the answer.
    /// Whether this unanswered outcome was withheld by `Limit::Laws`.
    #[must_use]
    pub fn withheld_by_laws(self) -> bool {
        matches!(
            self,
            Unanswered::Withheld(Unknown(Withheld::Limit(Limit::Laws)))
        )
    }

    /// Whether stopping in `Owing::Read` should promote in-place to `Owing::Every`.
    pub(crate) const fn promotes_from_read(self) -> bool {
        matches!(
            self,
            Unanswered::Faulted(Defect::UNCONFIRMED) | Unanswered::Withheld(_)
        )
    }
}

/// A function the caller computes, as a question that did not settle its
/// values names it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Unsettled(pub(crate) usize);

/// The most rounds of models one question states computed values of one
/// function against.
pub(crate) const MOST_COMPUTED: usize = 24;

/// A limit a procedure stops at.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Limit {
    /// Bounds that rationals meet were not decided over ints within the
    /// branches one question may take.
    Branches,
    /// A number left the range of `i128`.
    Range,
    /// The collections still stated new facts against each model after the
    /// rounds one question may take: a body that names a new member for
    /// each member, or sizes of sets that overlap.
    Instances,
    /// A set's size took more members than one set is given by name, or a
    /// list's length more than a model writes out.
    Members,
    /// The boolean search had the theories do more work than one question
    /// may.
    Search,
    /// Equality and another theory still held two views of some pair of
    /// terms after the rounds of ties one question may take.
    Interface,
    /// The laws still had instances to state after the rounds of instances
    /// one question may take.
    Laws,
    /// An int's decimal text has more digits than the decimal theory
    /// states.
    Digits,
}

impl From<OutOfRange> for Unknown {
    fn from(_: OutOfRange) -> Unknown {
        Unknown::limit(Limit::Range)
    }
}

impl fmt::Display for Unknown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            Withheld::Nonlinear => "a product of two unknowns",
            Withheld::Circular => "a model whose rows read each other in a circle",
            Withheld::Limit(Limit::Branches) => "the limit on branches over ints",
            Withheld::Limit(Limit::Range) => "a number out of the range the check computes",
            Withheld::Limit(Limit::Instances) => "the limit on rounds of facts about collections",
            Withheld::Limit(Limit::Members) => "the limit on members a set or a list is given by",
            Withheld::Limit(Limit::Search) => {
                "the limit on work of the boolean search: the question reads more facts of its calls than one search weighs, so a rule over fewer calls, or calls that state less, may be decided"
            }
            Withheld::Limit(Limit::Digits) => {
                return write!(
                    f,
                    "the limit of the decimal theory: it states the text of an int of at most {} digits",
                    crate::decimal::MOST_DIGITS
                );
            }
            Withheld::Limit(Limit::Interface) => "the limit on rounds of ties between theories",
            Withheld::Limit(Limit::Laws) => "the limit on rounds of instances of laws",
            Withheld::Unsettled(_) => {
                return write!(
                    f,
                    "the limit of {MOST_COMPUTED} rounds of models whose computed values were corrected"
                );
            }
        })
    }
}

/// The solver's own fault, never a property of what was built or asked.
/// Shown through its `Display`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Defect(Flaw);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Flaw {
    /// The search ended with an assignment, and a fact, an assumption or
    /// the negated goal does not evaluate to true in the model read from
    /// it.
    Unconfirmed,
    /// A fact a theory states, an instance of a law included, did not
    /// build, for this reason.
    Unbuilt(Error),
    /// A theory's proof that leaves cannot hold together did not check.
    Unjustified,
    /// A model's value of a term could not be read: a term no theory
    /// valued, a value of another sort than its term's, or a bound
    /// variable outside its binder.
    Unread,
    /// A fact was asked of terms not of its schema's shape.
    Misshapen,
}

impl Defect {
    /// The model found fails the question.
    pub(crate) const UNCONFIRMED: Defect = Defect(Flaw::Unconfirmed);
    /// A theory's conflict did not check.
    pub(crate) const UNJUSTIFIED: Defect = Defect(Flaw::Unjustified);
    /// A model's value of a term could not be read.
    pub(crate) const UNREAD: Defect = Defect(Flaw::Unread);
    /// A fact was asked of terms not of its schema's shape.
    pub(crate) const MISSHAPEN: Defect = Defect(Flaw::Misshapen);

    /// A fact a theory states did not build, refused for `why`.
    pub(crate) const fn unbuilt(why: Error) -> Defect {
        Defect(Flaw::Unbuilt(why))
    }
}

impl fmt::Display for Defect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            Flaw::Unconfirmed => "a solver fault: the model found fails the question",
            Flaw::Unjustified => "a solver fault: a theory's conflict did not check",
            Flaw::Unread => "a solver fault: a model's value of a term could not be read",
            Flaw::Misshapen => {
                "a solver fault: a fact a theory states is not of its schema's shape"
            }
            Flaw::Unbuilt(why) => {
                return write!(
                    f,
                    "a solver fault: a fact a theory states did not build: {why}"
                );
            }
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Is)]
#[is(on = Error)]
pub(crate) enum Refusal {
    /// A term is not of the sort its place takes: two terms of sorts that
    /// do not meet, a member that is not of the set's member sort, an
    /// argument that is not of the parameter's sort.
    #[is(built = "pub(crate)")]
    WrongSort,
    /// A function, a data variant or a data family was given more or fewer
    /// arguments, fields or sorts than it takes.
    #[is(built = "pub(crate)")]
    WrongCount,
    /// The key names a sort of another form or size, or a data family
    /// over other parameters.
    #[is(built = "pub(crate)")]
    KeyTaken,
    /// The data does not fit its sort: a function it names reads no value
    /// of the sort, or the tag's sort has not one value for each variant.
    #[is(built = "pub(crate)")]
    Misdeclared,
    /// The sort was made data of another declaration.
    #[is(built = "pub(crate)")]
    Redeclared,
    /// The sort is no data family's sort at its own parameters.
    #[is(built = "pub(crate)")]
    NotFamily,
    /// The data sort has no variant at the place, or the sort is no data.
    #[is(built = "pub(crate)")]
    NoVariant,
    /// A term reads a variable that a binder binds, outside that binder.
    #[is(built = "pub(crate)")]
    Unbound,
    /// A definition was held of a term that is no function's application.
    #[is(built = "pub(crate)")]
    NotApplied,
}

/// What building a term, a sort or a question refuses of what its caller
/// gave: the crate's one error. Shown through its `Display`.
#[derive(Clone, Copy, Hash, Debug)]
pub struct Error(pub(crate) Refusal);

/// What narrowing a term or a sort refuses: it is of another sort than the
/// one asked for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct WrongSort(());

impl WrongSort {
    pub(crate) const fn new() -> WrongSort {
        WrongSort(())
    }
}

impl From<WrongSort> for Error {
    fn from(_: WrongSort) -> Error {
        Error::WRONG_SORT
    }
}

/// Why a builder that compares or adds numbers gave no term: it refused
/// what it was given, or a number left the range the check computes. Its
/// one reader takes each variant its own way, so it stays an enum.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum NotBuilt {
    /// It refused what it was given.
    Refused(Error),
    /// A number left the range the check computes.
    Withheld(Unknown),
}

impl From<Error> for NotBuilt {
    fn from(why: Error) -> NotBuilt {
        NotBuilt::Refused(why)
    }
}

impl From<Unknown> for NotBuilt {
    fn from(why: Unknown) -> NotBuilt {
        NotBuilt::Withheld(why)
    }
}

impl From<OutOfRange> for NotBuilt {
    fn from(why: OutOfRange) -> NotBuilt {
        NotBuilt::Withheld(why.into())
    }
}

impl NotBuilt {
    /// What it is where the solver built the term for its own work: a
    /// refusal is then its own fault.
    pub(crate) fn halted(self) -> Unanswered {
        match self {
            NotBuilt::Refused(why) => Defect::unbuilt(why).into(),
            NotBuilt::Withheld(why) => why.into(),
        }
    }
}

// What building a term, a sort or a question refuses, in words.
fair_base::error!(Error(Refusal): fair_base::Cited {
    Refusal::WrongSort => ["a term of the wrong sort"],
    Refusal::WrongCount => ["the wrong count of arguments"],
    Refusal::KeyTaken => ["a key that names a sort of another form"],
    Refusal::Misdeclared => ["data that does not fit its sort"],
    Refusal::Redeclared => ["a sort declared as two kinds of data"],
    Refusal::NotFamily => ["a sort that is no data family's"],
    Refusal::NoVariant => ["a data variant the sort does not have"],
    Refusal::Unbound => ["a term of a binder read outside it"],
    Refusal::NotApplied => ["a definition of a term that is no function's application"],
});
