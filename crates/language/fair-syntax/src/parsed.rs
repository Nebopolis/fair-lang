//! The files of one set read into trees: std's, or one design's. Each file
//! keeps the id its set numbered it with, and the one door to a set's trees
//! and positions is [`Parsed`].

use std::collections::BTreeMap;
use std::sync::Arc;

use fair_base::{FolderPath, Name};
use fair_lang_base::{Diagnosed, Diags, FileId, Id, Span};

use crate::file::{File, Language};
use crate::handle::Node;
use crate::store::{NodeRef, Stored};
use crate::tree::{NodeId, Origin};

/// One file read, with where it lies. A copy shares the file's tree.
#[derive(Clone, Debug, Diagnosed)]
pub struct Source {
    folder: FolderPath,
    file: Arc<File>,
}

impl Source {
    /// The folder it lies in.
    #[must_use]
    pub const fn folder(&self) -> &FolderPath {
        &self.folder
    }

    /// The file as it was read.
    #[must_use]
    pub fn file(&self) -> &File {
        &self.file
    }
}

/// The id of each file of one set, by the key its reader names it with: a
/// key keeps its id for as long as one table numbers the files, whatever
/// files come and go.
#[derive(Clone, Debug)]
pub struct FileIds<K> {
    ids: BTreeMap<K, FileId>,
    keys: BTreeMap<FileId, K>,
    /// The id the next new key takes.
    next: FileId,
}

impl<K: Ord + Clone> FileIds<K> {
    /// The ids of std's files.
    #[must_use]
    pub fn std() -> FileIds<K> {
        FileIds::from(FileId::of_std(0))
    }

    /// The ids of a design's files.
    #[must_use]
    pub fn design() -> FileIds<K> {
        FileIds::from(FileId::of_design(0))
    }

    fn from(next: FileId) -> FileIds<K> {
        FileIds {
            ids: BTreeMap::new(),
            keys: BTreeMap::new(),
            next,
        }
    }

    /// The id of `key`: the one it holds, or the next.
    pub(crate) fn of(&mut self, key: &K) -> FileId {
        if let Some(id) = self.ids.get(key) {
            return *id;
        }
        let id = self.next;
        self.next = id.after();
        self.ids.insert(key.clone(), id);
        self.keys.insert(id, key.clone());
        id
    }

    /// The id `key` holds, where it holds one.
    #[must_use]
    pub fn id(&self, key: &K) -> Option<FileId> {
        self.ids.get(key).copied()
    }

    /// The key that holds `id`, where one does.
    #[must_use]
    pub fn key(&self, id: FileId) -> Option<&K> {
        self.keys.get(&id)
    }

    /// The id the next new key would take.
    #[must_use]
    pub const fn next(&self) -> FileId {
        self.next
    }
}

/// The files of std, or of one design, read into trees by one grammar: of
/// std, each a module named by its one step under the root, and of a
/// design, each in the folders of its path under the top one, which a
/// message calls the root.
#[derive(Clone, Debug)]
pub struct Parsed {
    language: Arc<Language>,
    root: Name,
    files: BTreeMap<FileId, Source>,
}

impl Diagnosed for Parsed {
    fn diags<'a>(&'a self, out: &mut Diags<'a>) {
        self.files.diags(out);
    }
}

/// The file `id`.
///
/// # Panics
/// This set holds no file `id`: see [`Parsed::holds`].
impl std::ops::Index<FileId> for Parsed {
    type Output = File;

    fn index(&self, id: FileId) -> &File {
        self.files[&id].file()
    }
}

impl Parsed {
    /// Reads each of `files`, a key, the folder it lies in and its text,
    /// under the folder `root`, by `language`, each file by the id `ids`
    /// gives its key.
    pub fn read<'t, K: Ord + Clone>(
        language: &Arc<Language>,
        root: Name,
        ids: &mut FileIds<K>,
        files: impl IntoIterator<Item = (K, FolderPath, &'t str)>,
    ) -> Parsed {
        Parsed::read_marked(
            language,
            root,
            ids,
            files
                .into_iter()
                .map(|(key, folder, text)| (key, folder, false, text)),
        )
    }

    /// Reads each of `files`, requiring `# fair <current>` on line 1 of every
    /// file marked `require_version` (such as `project.fair`).
    pub fn read_marked<'t, K: Ord + Clone>(
        language: &Arc<Language>,
        root: Name,
        ids: &mut FileIds<K>,
        files: impl IntoIterator<Item = (K, FolderPath, bool, &'t str)>,
    ) -> Parsed {
        let read = |(key, folder, require_version, text): (K, FolderPath, bool, &str)| {
            let id = ids.of(&key);
            let file = if require_version {
                language.read_project(id, text)
            } else {
                language.read(id, text)
            };
            (
                id,
                Source {
                    folder,
                    file: Arc::new(file),
                },
            )
        };
        Parsed {
            language: Arc::clone(language),
            root,
            files: files.into_iter().map(read).collect(),
        }
    }

    /// The top folder of the files, which a message calls the root.
    #[must_use]
    pub const fn root(&self) -> &Name {
        &self.root
    }

    /// The file `id` as it was read, where this set holds it.
    #[must_use]
    pub fn file(&self, id: FileId) -> Option<&File> {
        self.source(id).map(Source::file)
    }

    /// The file `id` with where it lies, where this set holds it.
    #[must_use]
    pub fn source(&self, id: FileId) -> Option<&Source> {
        self.files.get(&id)
    }

    /// Each file with its id, in the order of the ids.
    pub fn sources(&self) -> impl Iterator<Item = (FileId, &Source)> {
        self.files.iter().map(|(id, source)| (*id, source))
    }

    /// The language that read the files.
    #[must_use]
    pub const fn language(&self) -> &Arc<Language> {
        &self.language
    }

    /// Where the node `node` came from.
    fn origin(&self, node: NodeRef) -> Option<Origin> {
        let file = self.file(node.file)?;
        Some(file.tree().store().origin(node.slot))
    }

    /// The bytes `node` was read from. None for a node made without text
    /// and for a file this set does not hold.
    #[must_use]
    pub fn span(&self, node: NodeRef) -> Option<Span> {
        self.origin(node)?.span()
    }

    /// Whether this set holds the file `id`.
    #[must_use]
    pub fn holds(&self, id: FileId) -> bool {
        self.files.contains_key(&id)
    }

    /// The node at `at` of any arena, a position a later stage kept, where
    /// this set holds its file.
    #[must_use]
    pub fn decl<D: Stored>(&self, at: NodeId<Id<D>>) -> Option<Node<'_, D>> {
        Some(self.file(at.file)?.handles().node(at.slot))
    }

    /// The outline spot of the folder's `via` line whose record's name ends at `at`.
    #[must_use]
    pub fn via_of(&self, at: NodeRef) -> Option<NodeId<crate::Spot>> {
        let spot = self.file(at.file)?.via_of(at.slot)?;
        Some(NodeId {
            file: at.file,
            slot: spot,
        })
    }

    /// The name written at `node`, where this set holds its file and `node` is a name or member.
    #[must_use]
    pub fn name_at(&self, node: NodeRef) -> Option<&fair_base::Name> {
        self.file(node.file)?.name_at(node.slot)
    }
}
