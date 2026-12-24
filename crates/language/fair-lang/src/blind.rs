//! A design without the names, comments and texts of its writer, for a reader
//! who is to learn from its lines alone.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{DesignPath, FolderPath, Name, NodePath, TextFile};
use fair_edit::{DesignTexts as _, Sheet};
use fair_lang_base::{FileId, Span};
use fair_names::symbols::Sym;
use fair_sema::model::declared::kind;
use fair_syntax::Change;

use crate::{Design, DesignChange, DesignFiles, Error};

/// A copy of a design with nothing in it that explains itself.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Blinded {
    /// The files of the copy, with an ids table of its own, as a write into an
    /// empty folder.
    pub copy: DesignChange,
    /// Each name of the copy, with the path of what it stands for.
    pub key: Vec<(Name, NodePath)>,
}

/// The letters a text is written with in a copy, for `a` to `z`. Each stands
/// for one letter, so texts that were equal, or one the start of the other,
/// still are.
const LETTERS: [char; 26] = [
    'q', 'w', 'x', 'r', 't', 'y', 'u', 'h', 'o', 'p', 'l', 'k', 'j', 'g', 'f', 'd', 's', 'a', 'z',
    'c', 'v', 'b', 'n', 'm', 'i', 'e',
];

fn lettered(letter: char) -> char {
    let nth = (letter.to_ascii_lowercase() as usize).wrapping_sub('a' as usize);
    match LETTERS.get(nth) {
        Some(other) if letter.is_ascii_uppercase() => other.to_ascii_uppercase(),
        Some(other) => *other,
        None => letter,
    }
}

/// The names of a copy: the first letter of what each stands for, as `f` for
/// a function, and a number.
#[derive(Default)]
struct Names {
    of: BTreeMap<Sym, Name>,
    last: BTreeMap<Name, usize>,
}

impl Names {
    fn of(&mut self, sym: Sym) -> Name {
        if let Some(name) = self.of.get(&sym) {
            return name.clone();
        }
        let letter = sym.kind().text().get(..1).and_then(|one| one.parse().ok());
        let letter = letter.unwrap_or(fair_base::fixed!(Name, "n"));
        let last = self.last.entry(letter.clone()).or_insert(0);
        *last += 1;
        let name = letter.numbered(*last);
        self.of.insert(sym, name.clone());
        name
    }
}

impl Design {
    /// This design with an opaque name for each name it declares, other
    /// letters in each text, and no comment. The names of std, and of the forms
    /// of the language, stay. It checks as this design does, but where a rule
    /// rests on the letters of a text.
    ///
    /// # Errors
    /// A file of the design does not read.
    pub fn blinded(&self) -> Result<Blinded, Error> {
        // A file that does not read is refused by its own name.
        self.minted(None)?;
        // With each field written out, a name stands for one thing.
        let plain = self.changed_by(|sheet| sheet.plain());
        let model = plain.modelled();
        let names = model.signed().names();
        let own: BTreeSet<Sym> = names.symbols().design_ids().collect();
        let mut written: BTreeMap<(FileId, u32, u32), (Sym, NodePath)> = BTreeMap::new();
        for (decl, is) in model.names_written() {
            // The language itself reads these by their names.
            let is_fixed =
                decl.as_kind::<kind::FormName>().is_some() || decl.name().as_str() == "self";
            if own.contains(&decl.sym()) && !is_fixed {
                let at = model.span(is.node);
                let stands = (decl.sym(), decl.path());
                written.insert((at.file(), at.start(), at.end()), stands);
            }
        }
        let mut opaque = Names::default();
        let mut key = Vec::new();
        let mut changes: BTreeMap<FileId, Vec<Change>> = BTreeMap::new();
        for ((file, start, end), (sym, path)) in written {
            let is_new = !opaque.of.contains_key(&sym);
            let name = opaque.of(sym);
            if is_new {
                key.push((name.clone(), path));
            }
            changes.entry(file).or_default().push(Change {
                at: Span::between(file, start, end),
                becomes: name.to_string(),
            });
        }
        let blind = plain.changed_by(|sheet| {
            let letters = sheet.lettering().into_iter().map(|at| {
                let run = sheet.text_over(at).unwrap_or_default();
                let becomes = run.chars().map(lettered).collect();
                Change { at, becomes }
            });
            let mut of_file = changes.remove(&sheet.id()).unwrap_or_default();
            of_file.extend(letters);
            of_file
        });
        let mut files = DesignFiles::default();
        let texts = blind.files().texts().iter();
        let texts = texts.filter_map(|(file, text)| Some((file.as_fair()?, text)));
        for (nth, (path, text)) in texts.enumerate() {
            let mut folder = Vec::new();
            for deep in 1..=path.folder().names().len() {
                let above = path.folder().names().iter().take(deep).cloned();
                let sym = names.reach(FolderPath::of(above).names());
                folder.extend(sym.map(|sym| opaque.of(sym)));
            }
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
