//! Whose instance a place is read of, sealed.

use fair_lang_base::Diagnosed;

use fair_names::symbols::MachineId;
use fair_types::Signatures;
use fair_types::kind::TyId;

/// Whose instance a place is read of: the doer's, which a call puts its
/// caller's in place of, or a machine's.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub(crate) enum Whose {
    /// The machine's that does the function or effect whose signature
    /// names the place. A call puts its caller's instance there.
    Doer,
    /// The one a machine runs over.
    Machine(MachineId),
    /// Any one member of those a machine runs an instance for, whichever
    /// takes a step.
    AnyMember(MachineId),
}

impl Whose {
    /// The one `machine` runs over.
    pub(crate) const fn of_machine(machine: MachineId) -> Whose {
        Whose::Machine(machine)
    }

    /// Whether it is the doer's, which a call puts its caller's in place of.
    pub(crate) const fn is_doer(self) -> bool {
        match self {
            Whose::Doer => true,
            Whose::Machine(_) | Whose::AnyMember(_) => false,
        }
    }

    /// The machine whose instance it is, none for the doer.
    pub(crate) const fn machine(self) -> Option<MachineId> {
        match self {
            Whose::Machine(machine) | Whose::AnyMember(machine) => Some(machine),
            Whose::Doer => None,
        }
    }

    /// The type of the instance, `doer` being the type of the doer's.
    pub(crate) fn ty(self, sigs: Signatures<'_>, doer: Option<TyId>) -> Option<TyId> {
        match self {
            Whose::Machine(machine) | Whose::AnyMember(machine) => sigs.of(machine).ok()?.instance,
            Whose::Doer => doer,
        }
    }
}
