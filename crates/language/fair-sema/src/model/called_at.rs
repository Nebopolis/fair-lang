//! The place a callee's signature names, at one call, sealed.

use super::place::Place;

/// A place a callee's signature names, at one call: the place the call
/// reaches, or a parameter's whose argument names none or is not given.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Called {
    /// The place the call reaches.
    At(Place),
    /// A parameter's, whose argument names no place.
    NoPlace,
    /// A parameter's that the call gives no argument.
    NoArg,
}

impl Called {
    /// The place, none where the argument names none.
    pub(crate) fn place(self) -> Option<Place> {
        match self {
            Called::At(place) => Some(place),
            Called::NoPlace | Called::NoArg => None,
        }
    }

    /// Whether the call may reach every place through it, `writes` being
    /// whether the callee writes it: an argument that names no place reads
    /// only its own terms, but may be written anywhere, and a missing one
    /// may be anything.
    pub(crate) const fn opens(&self, writes: bool) -> bool {
        match self {
            Called::At(_) => false,
            Called::NoPlace => writes,
            Called::NoArg => true,
        }
    }
}
