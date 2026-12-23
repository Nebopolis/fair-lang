//! What a `use` line gives a file, sealed.

use fair_lang_base::Diagnosed;

use crate::symbols::{Group, ModuleId, Sym};

/// What a `use` line gives a file.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum Import {
    /// `use m { x }`: the name `x` of the module.
    Name(Sym),
    /// `use a.m`: the module by its last name, which means the module.
    Module(ModuleId),
}

impl Import {
    /// The name it brings, none where it brings a module: decided for each.
    #[must_use]
    pub(crate) const fn name(self) -> Option<Sym> {
        match self {
            Import::Name(given) => Some(given),
            Import::Module(_) => None,
        }
    }

    /// What it brings in, whichever it is.
    #[must_use]
    pub(crate) fn symbol(self) -> Sym {
        match self {
            Import::Name(given) => given,
            Import::Module(module) => module.symbol(),
        }
    }
}
