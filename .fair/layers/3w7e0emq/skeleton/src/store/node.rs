//! The forms of a term in the store: the crate matches a node.

use super::head::Symbol;
use super::sort::TermId;
use super::sort::held::{FinValue, Sort};
use super::value::Value;
use crate::difference::Gaps;

/// The forms of a node, one payload each. Their fields are the store's,
/// and each has read methods.
pub(crate) mod forms {
    use super::super::sort::TermId;
    use super::super::sort::held::{AnySort, Sort};
    use super::{ConstantValue, EqualityLeaf, Owned, Symbol, Unfolds};
    use crate::linear::{Linear, Sides};

    /// A truth, a value of a finite sort or a char written.
    #[derive(Clone, PartialEq, Eq, Hash, Debug)]
    pub(crate) struct Constant(pub(in crate::store) ConstantValue);

    /// A term a model gives a value of its own.
    #[derive(Clone, PartialEq, Eq, Hash, Debug)]
    pub(crate) struct Own(pub(in crate::store) Owned);

    /// The variable an `every` or a law binds, by its sort and the count of
    /// binders open around it.
    #[derive(Clone, PartialEq, Eq, Hash, Debug)]
    pub(crate) struct Local(pub(in crate::store) Sort, pub(in crate::store) usize);

    /// `¬ t`.
    #[derive(Clone, PartialEq, Eq, Hash, Debug)]
    pub(crate) struct Not(pub(in crate::store) TermId);

    /// Each part holds.
    #[derive(Clone, PartialEq, Eq, Hash, Debug)]
    pub(crate) struct And(pub(in crate::store) Box<[TermId]>);

    /// Some part holds.
    #[derive(Clone, PartialEq, Eq, Hash, Debug)]
    pub(crate) struct Or(pub(in crate::store) Box<[TermId]>);

    /// A linear sum.
    #[derive(Clone, PartialEq, Eq, Hash, Debug)]
    pub(crate) struct Sum(pub(in crate::store) Linear);

    /// A product of two sums that both read a variable.
    #[derive(Clone, PartialEq, Eq, Hash, Debug)]
    pub(crate) struct Product(pub(in crate::store) TermId, pub(in crate::store) TermId);

    /// A leaf of arithmetic.
    #[derive(Clone, PartialEq, Eq, Hash, Debug)]
    pub(crate) struct AtMost(pub(in crate::store) Box<Sides>);

    /// A leaf of equality: the two are one value.
    #[derive(Clone, PartialEq, Eq, Hash, Debug)]
    pub(crate) struct Same(pub(in crate::store) TermId, pub(in crate::store) TermId);

    /// The head at the arguments, which equality holds congruent.
    #[derive(Clone, PartialEq, Eq, Hash, Debug)]
    pub(crate) struct App {
        pub(in crate::store) head: Symbol,
        pub(in crate::store) args: Box<[TermId]>,
    }

    /// `[cond, then, other]`: the value of `then` where `cond` holds, else
    /// of `other`, of a sort other than the bool one. A model values it as
    /// a variable, and the facts of its two cases hold it to the one its
    /// condition picks.
    #[derive(Clone, PartialEq, Eq, Hash, Debug)]
    pub(crate) struct Ite(pub(in crate::store) [TermId; 3]);

    /// The body holds of every member of the set, with `var` for the member.
    #[derive(Clone, PartialEq, Eq, Hash, Debug)]
    pub(crate) struct Every {
        pub(in crate::store) set: TermId,
        pub(in crate::store) var: TermId,
        pub(in crate::store) body: TermId,
    }

    /// The body holds at every value of the variables, and at every sort of
    /// the opaque sorts `params` stand for. Each trigger is a set of terms
    /// that together read every variable, and an instance is the body at
    /// the values a set of terms the search meets binds, and at their sorts.
    #[derive(Clone, PartialEq, Eq, Hash, Debug)]
    pub(crate) struct Forall {
        pub(in crate::store) params: Box<[AnySort]>,
        pub(in crate::store) vars: Box<[TermId]>,
        pub(in crate::store) body: TermId,
        pub(in crate::store) triggers: Box<[Box<[TermId]>]>,
        pub(in crate::store) unfolds: Unfolds,
    }

    impl Not {
        /// The term negated.
        pub(crate) fn of(&self) -> TermId {
            todo!()
        }
    }

    impl And {
        /// The parts.
        pub(crate) fn parts(&self) -> &[TermId] {
            todo!()
        }
    }

    impl Or {
        /// The parts.
        pub(crate) fn parts(&self) -> &[TermId] {
            todo!()
        }
    }

    impl Sum {
        /// The sum.
        pub(crate) fn sum(&self) -> &Linear {
            todo!()
        }
    }

    impl Product {
        /// The two factors.
        pub(crate) fn factors(&self) -> (TermId, TermId) {
            todo!()
        }
    }

    impl AtMost {
        /// The bound the leaf states, and the one that holds where it fails.
        pub(crate) fn sides(&self) -> &Sides {
            todo!()
        }
    }

    impl Same {
        /// The two terms.
        pub(crate) fn sides(&self) -> (TermId, TermId) {
            todo!()
        }

        /// What it states as a leaf of equality: its two terms one.
        pub(crate) fn leaf(&self) -> EqualityLeaf<'_> {
            todo!()
        }
    }

    impl App {
        /// What it states as a leaf of equality: that it is true.
        pub(crate) fn leaf(&self) -> EqualityLeaf<'_> {
            todo!()
        }

        /// The head applied.
        pub(crate) fn head(&self) -> Symbol {
            todo!()
        }

        /// The arguments.
        pub(crate) fn args(&self) -> &[TermId] {
            todo!()
        }
    }

    impl Ite {
        /// The condition, the case where it holds and the case where it
        /// fails.
        pub(crate) fn parts(&self) -> [TermId; 3] {
            todo!()
        }
    }

    impl Every {
        /// The set.
        pub(crate) fn set(&self) -> TermId {
            todo!()
        }

        /// The variable that stands for the member.
        pub(crate) fn var(&self) -> TermId {
            todo!()
        }

        /// The body.
        pub(crate) fn body(&self) -> TermId {
            todo!()
        }
    }

    impl Forall {
        /// The opaque sorts it holds at every sort of.
        pub(crate) fn params(&self) -> &[AnySort] {
            todo!()
        }

        /// The variables.
        pub(crate) fn vars(&self) -> &[TermId] {
            todo!()
        }

        /// The triggers.
        pub(crate) fn triggers(&self) -> &[Box<[TermId]>] {
            todo!()
        }

        /// Which of its instances a model needs.
        pub(crate) fn unfolds(&self) -> Unfolds {
            todo!()
        }
    }
}

/// One form of term. Its parts are terms built before it.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Node {
    Constant(forms::Constant),
    Own(forms::Own),
    Local(forms::Local),
    Not(forms::Not),
    And(forms::And),
    Or(forms::Or),
    Sum(forms::Sum),
    Product(forms::Product),
    AtMost(forms::AtMost),
    /// A leaf of difference logic: a gap between two time points.
    Within(Box<Gaps>),
    Same(forms::Same),
    App(forms::App),
    Ite(forms::Ite),
    Every(forms::Every),
    Forall(forms::Forall),
}

/// What a leaf of equality states, as [`Node::equality_leaf`] gives it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum EqualityLeaf<'n> {
    /// The two terms are one.
    Same(TermId, TermId),
    /// The application, of the bool sort, is true.
    Holds(&'n forms::App),
}

impl Node {
    /// Whether a model values it as a variable: a term with a value of its
    /// own, and a choice.
    pub(crate) fn valued_as_variable(&self) -> bool {
        todo!()
    }

    /// Whether an enumeration of small models picks its value, where it
    /// reads no bound variable: a term with a value of its own, and an
    /// application read from a table. A choice is none: its condition
    /// picks its value.
    #[cfg(test)]
    pub(crate) fn free_choice(&self) -> bool {
        todo!()
    }

    /// What it states as a leaf of equality, where it is one: two terms
    /// one, or an application held to a truth.
    pub(crate) fn equality_leaf(&self) -> Option<EqualityLeaf<'_>> {
        todo!()
    }

    /// Whether a trigger can stand on it, so that, closed, it joins the
    /// terms laws are matched against: an application of a function or of
    /// an operation on collections, and a product.
    pub(crate) fn triggers(&self) -> bool {
        todo!()
    }

    /// The term with a value of its own it is, none for any other node.
    #[cfg(test)]
    pub(crate) fn as_own(&self) -> Option<&forms::Own> {
        todo!()
    }
}

/// A constant written into the store, unlike every other.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum ConstantValue {
    /// A truth.
    Truth(bool),
    /// A value of a finite sort.
    Value(FinValue),
    /// A char written.
    Char(char),
}

impl ConstantValue {
    /// Its value in every model.
    pub(crate) fn value(self) -> Value {
        todo!()
    }

    /// The truth it is, none for a value or a char.
    pub(crate) fn truth(self) -> Option<bool> {
        todo!()
    }
}

impl forms::Constant {
    /// The constant.
    pub(crate) fn constant(&self) -> ConstantValue {
        todo!()
    }
}

/// A term a model gives a value of its own.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Owned {
    /// A variable, by the place of its key.
    Var(Sort, usize),
    /// A value a theory chose for a term, as `Chosen` says.
    Witness(Sort, TermId, Chosen),
}

impl Owned {
    pub(super) fn sort(self) -> Sort {
        todo!()
    }
}

impl forms::Own {
    /// Whether it is a value a theory chose for a term.
    pub(crate) fn is_witness(&self) -> bool {
        todo!()
    }

    /// The term a `Chosen::Fails` witness was introduced for, if this is one.
    pub(crate) fn fails_witness_of(&self) -> Option<TermId> {
        todo!()
    }
}

/// What a witness of a term is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Chosen {
    /// A value that fails the term: a member that fails an `every`, one
    /// that tells two sets apart, or a place or key that tells two apart.
    Fails,
    /// The set's member at this place, counted from 1, where it has that
    /// many.
    Nth(u32),
    /// The outer list place whose inner sequence holds a member of a flattened list.
    Outer,
    /// A place in a sequence whose element satisfies a `SeqCount` predicate.
    CountPos,
    /// A place in a sequence whose element fails a `SeqCount` predicate.
    CountNeg,
}

/// Which instances of a law a model needs before it answers.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Unfolds {
    /// Every instance its triggers match, each true in the model: nothing
    /// else says what the functions it reads give.
    Kept,
    /// Every instance its triggers match: a model found where the search
    /// left one out is no answer. The law follows from what its operations
    /// are, which whoever asked computes, so a model that leaves an
    /// instance open is no worse.
    Every,
    /// The instances the search reached: the law defines a function, and a
    /// model found where the search left an instance out may give the
    /// function a value its definition does not there, which whoever asked
    /// confirms by computing the function.
    Reached,
}

impl Unfolds {
    /// The most generations of the law's instances one question states.
    pub(crate) const fn generations(self) -> usize {
        todo!()
    }

    /// Whether each instance stated has to be true in a model.
    pub(crate) const fn keeps(self) -> bool {
        todo!()
    }

    /// Whether a model found with an instance left out is no answer, so a
    /// law left unfolded withholds it.
    pub(crate) fn withholds(self) -> bool {
        todo!()
    }
}
