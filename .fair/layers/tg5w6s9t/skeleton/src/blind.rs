//! A design without the names, comments and texts of its writer, for a reader
//! who is to learn from its lines alone.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fair_base::{DesignPath, FolderPath, Name, NodePath, TextFile};
use fair_edit::{DesignTexts as _, Sheet};
use fair_names::symbols::{Sym, SymbolKind};
use fair_sema::model::declared::kind;
use fair_syntax::{Change, Kw};

use crate::{Design, DesignChange, DesignFiles, Error};

/// A copy of a design with nothing in it that explains itself.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Blinded {
    /// The files of the copy, with an ids table of its own, as a write into an
    /// empty folder.
    pub copy: DesignChange,
    /// Each name of the copy.
    pub key: Vec<BlindName>,
}

/// A name of a blinded copy.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BlindName {
    /// The name.
    pub name: Name,
    /// The word of the design it is written for.
    pub word: Name,
    /// Each thing of the design that has that word for its name.
    pub stands_for: Vec<NodePath>,
}

impl fmt::Display for BlindName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// The letters a text is written with in a copy, for `a` to `z`. Another letter
/// changes places with the one beside it. Each stands for one letter, so texts
/// that were equal, or one the start of the other, still are.
const LETTERS: [char; 26] = [
    'q', 'w', 'x', 'r', 't', 'y', 'u', 'o', 'h', 'p', 'l', 'k', 'j', 'g', 'f', 'd', 's', 'a', 'z',
    'c', 'v', 'b', 'n', 'm', 'i', 'e',
];

fn lettered(letter: char) -> char {
    todo!()
}

/// The words of a copy, one for each word of the design: the first letter of
/// what it names first, as `f` for a function, and a number.
struct Words {
    of: BTreeMap<Name, Name>,
    last: BTreeMap<Name, usize>,
    /// The words the design shares with std and the forms of the language.
    kept: BTreeSet<Name>,
}

impl Words {
    /// The word for `word`, which names a thing of `kind` first.
    fn of(&mut self, word: &Name, kind: SymbolKind) -> Option<Name> {
        todo!()
    }
}

impl Design {
    /// This design with an opaque word for each word it names a thing by, other
    /// letters in each text, and no comment. A word that it shares with std or
    /// the language stays. It checks as this design does, but where a rule rests
    /// on the letters of a text or a name.
    ///
    /// # Errors
    /// A file of the design does not read.
    pub fn blinded(&self) -> Result<Blinded, Error> {
        todo!()
    }

    /// This design with the changes `of` gives of each file made.
    fn changed_by(&self, mut of: impl FnMut(Sheet<'_>) -> Vec<Change>) -> Design {
        todo!()
    }
}
