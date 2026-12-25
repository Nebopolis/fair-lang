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
        write!(f, "{}\t{}", self.name, self.word)?;
        self.stands_for
            .iter()
            .try_for_each(|path| write!(f, "\t{path}"))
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
    let nth = (letter.to_ascii_lowercase() as usize).wrapping_sub('a' as usize);
    match LETTERS.get(nth) {
        Some(other) if letter.is_ascii_uppercase() => other.to_ascii_uppercase(),
        Some(other) => *other,
        None => match char::from_u32(u32::from(letter) ^ 1) {
            Some(beside) if beside.is_alphabetic() && !letter.is_ascii() => beside,
            _ => letter,
        },
    }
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
        if self.kept.contains(word) || word.as_str().parse::<Kw>().is_ok() {
            return None;
        }
        if let Some(name) = self.of.get(word) {
            return Some(name.clone());
        }
        let letter = kind.text().get(..1).and_then(|one| one.parse().ok());
        let letter = letter.unwrap_or(fair_base::fixed!(Name, "n"));
        let last = self.last.entry(letter.clone()).or_insert(0);
        let name = loop {
            *last += 1;
            let name = letter.numbered(*last);
            if !self.kept.contains(&name) {
                break name;
            }
        };
        self.of.insert(word.clone(), name.clone());
        Some(name)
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
        // A file that does not read is refused by its own name.
        self.minted(None)?;
        let model = self.modelled();
        let own: BTreeSet<Sym> = (model.signed().names().symbols().design_ids()).collect();
        let mut words = Words {
            of: BTreeMap::new(),
            last: BTreeMap::new(),
            kept: BTreeSet::new(),
        };
        let mut stands: BTreeMap<Name, BTreeSet<(SymbolKind, NodePath)>> = BTreeMap::new();
        for (decl, _) in model.names_written() {
            // The language itself reads these by their names.
            let is_fixed =
                decl.as_kind::<kind::FormName>().is_some() || decl.name().as_str() == "self";
            if is_fixed || !own.contains(&decl.sym()) {
                words.kept.insert(decl.name().clone());
            } else {
                let stands = stands.entry(decl.name().clone()).or_default();
                stands.insert((decl.sym().kind(), decl.path()));
            }
        }
        let names = model.signed().names();
        for path in self.files().paths() {
            let folder = path.folder().names();
            for deep in 1..=folder.len() {
                let above = folder.get(..deep).unwrap_or_default();
                if let (Some(sym), Some((name, up))) = (names.reach(above), above.split_last()) {
                    let path = NodePath::under(up.iter().cloned(), name.clone());
                    let stands = stands.entry(name.clone()).or_default();
                    stands.insert((sym.kind(), path));
                }
            }
        }
        let mut opaque = |word: &Name| words.of(word, stands.get(word)?.first()?.0);
        let blind = self.changed_by(|sheet| {
            let mut out = sheet.comments();
            for (at, word) in sheet.names_spelled() {
                if let Some(name) = opaque(&word) {
                    let becomes = name.to_string();
                    out.push(Change { at, becomes });
                }
            }
            out.extend(sheet.lettering().into_iter().map(|at| {
                let run = sheet.text_over(at).unwrap_or_default();
                let becomes = run.chars().map(lettered).collect();
                Change { at, becomes }
            }));
            out
        });
        let mut files = DesignFiles::default();
        let texts = blind.files().texts().iter();
        let texts = texts.filter_map(|(file, text)| Some((file.as_fair()?, text)));
        for (nth, (path, text)) in texts.enumerate() {
            let folder = path.folder().names().iter();
            let folder = folder.map(|name| opaque(name).unwrap_or_else(|| name.clone()));
            let folder: Vec<Name> = folder.collect();
            let path = if path.is_project() {
                path.clone()
            } else {
                let stem = fair_base::fixed!(Name, "file").numbered(nth + 1);
                DesignPath::of(&FolderPath::of(folder), &stem)
            };
            files.put(&TextFile::Fair(path), text.clone());
        }
        let copy = self.load_again(files);
        let files = copy.fmt(None)?.onto(copy.files());
        let key = (words.of.iter())
            .map(|(word, name)| BlindName {
                name: name.clone(),
                word: word.clone(),
                stands_for: (stands.get(word).into_iter().flatten())
                    .map(|(_, path)| path.clone())
                    .collect(),
            })
            .collect();
        Ok(Blinded {
            copy: DesignChange::between(&DesignFiles::default(), &files),
            key,
        })
    }

    /// This design with the changes `of` gives of each file made.
    fn changed_by(&self, mut of: impl FnMut(Sheet<'_>) -> Vec<Change>) -> Design {
        let mut files = self.files().clone();
        for sheet in self.sheets() {
            if let Some(changed) = files.changed(sheet.path, &of(sheet)) {
                files = changed;
            }
        }
        self.load_again(files)
    }
}
