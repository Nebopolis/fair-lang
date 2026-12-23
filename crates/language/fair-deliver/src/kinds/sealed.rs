//! The seals of the forms, the scope rules and a declaration, with what a
//! deliverable ships and what its scope holds, which each form and each
//! rule reads by itself.

use std::any::Any;
use std::collections::BTreeSet;
use std::fmt;

use fair_base::{
    DeclaredCode, DeliverablePlace, FolderPath, Is, PartKey, RepoDir, RepoEntry, RepoPath,
};
use fair_lang_derive::OwnEnum;
use fair_names::language::LibraryEnum;
use fair_std::{DeliverModule, KindRecord, ScopeRule};

use super::{
    CodeFolder, Covering, Form, Grouping, HeadedFile, HeadedPath, HeadedTarget, KindDecl,
    KindField, PlainFolder, Rule,
};
use crate::KindName;
use crate::scope::{DeclaredOn, ReadDeliverable, UnreadDeliverable};

/// What a grouping deliverable's scope holds: whole folders, and the deliverables of the kind it groups that they hold, its members. Only the resolve of a scope makes one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupingScope {
    pub(crate) folders: BTreeSet<FolderPath>,
    pub(crate) members: BTreeSet<fair_base::NodeKey>,
    pub(crate) public: BTreeSet<FolderPath>,
}

impl GroupingScope {
    /// Its folder and each folder under it, less those that declare a deliverable of its kind.
    pub(crate) const fn folders(&self) -> &BTreeSet<FolderPath> {
        &self.folders
    }

    /// The folders of the members a folder outside its scope may import.
    #[must_use]
    pub(crate) const fn public(&self) -> &BTreeSet<FolderPath> {
        &self.public
    }
}

/// How far a covering deliverable reaches into what it covers: the `deliver`
/// module's enum of the same word, written from these variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, OwnEnum)]
pub enum DeliverReach {
    /// What its folder sees: its folder's nodes and the nodes and sections other folders export.
    Public,
    /// Any node, section or folder, by its full path.
    Internals,
}

impl LibraryEnum for DeliverReach {}

/// What a covering deliverable's scope holds: the parts it covers, and
/// what of them its reader sees. Only the resolve of a scope makes one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoveringScope {
    pub(crate) parts: BTreeSet<PartKey>,
    pub(crate) reach: DeliverReach,
    pub(crate) ephemeral: bool,
}

impl CoveringScope {
    /// The scope a stated covering deliverable resolves to: `whole` gives the folders it covers when it sits on its folder.
    pub(crate) fn stated(
        on: &CoverOn,
        reach: DeliverReach,
        ephemeral: bool,
        whole: impl FnOnce() -> BTreeSet<FolderPath>,
    ) -> CoveringScope {
        let parts = match on {
            CoverOn::Folder(_) => whole().into_iter().map(PartKey::Folder).collect(),
            CoverOn::Named { covers, .. } => covers.clone(),
        };
        CoveringScope {
            parts,
            reach,
            ephemeral,
        }
    }

    /// Its folder and each folder under it, less those that declare a deliverable of its kind, or the parts it names.
    #[must_use]
    pub(crate) const fn parts(&self) -> &BTreeSet<PartKey> {
        &self.parts
    }
}

/// The folder every deliverable's path is written from, `design/`.
fn design() -> RepoDir {
    RepoDir::from(&FolderPath::top())
}

#[derive(Clone, Debug, PartialEq, Eq, Is)]
#[is(on = Ships)]
enum Shipment {
    /// A folder whose files ties read as code, as a crate's.
    CodeFolder(RepoDir),
    /// One file whose sections ties place nodes in, as a page's.
    HeadedFile(RepoPath),
    /// One headed file or a folder of headed files, as a unified docs deliverable's.
    HeadedTarget(HeadedPath),
    /// A folder ties name nothing of, as a workspace's.
    PlainFolder(RepoDir),
}

/// What a deliverable ships in the repository, read once from its path by its kind's form, which reads it back alone ([`Shipper::of`]).
#[derive(Clone, Debug)]
pub struct Ships(Shipment);

impl Ships {
    /// Whether it and `other`, declared on one folder, write a place the same way, so the later is left out: a plain folder writes none.
    pub(crate) const fn places_as(&self, other: &Ships) -> bool {
        match (&self.0, &other.0) {
            (Shipment::CodeFolder(_), Shipment::CodeFolder(_))
            | (
                Shipment::HeadedFile(_) | Shipment::HeadedTarget(_),
                Shipment::HeadedFile(_) | Shipment::HeadedTarget(_),
            ) => true,
            (
                Shipment::CodeFolder(_),
                Shipment::HeadedFile(_) | Shipment::HeadedTarget(_) | Shipment::PlainFolder(_),
            )
            | (
                Shipment::HeadedFile(_) | Shipment::HeadedTarget(_),
                Shipment::CodeFolder(_) | Shipment::PlainFolder(_),
            )
            | (
                Shipment::PlainFolder(_),
                Shipment::CodeFolder(_)
                | Shipment::HeadedFile(_)
                | Shipment::HeadedTarget(_)
                | Shipment::PlainFolder(_),
            ) => false,
        }
    }

    /// How it writes a place, as a finding names it.
    pub(crate) const fn place(&self) -> &'static str {
        match self.0 {
            Shipment::CodeFolder(_) => "code files",
            Shipment::HeadedFile(_) | Shipment::HeadedTarget(_) => "headings",
            Shipment::PlainFolder(_) => "nothing",
        }
    }

    /// Whether what it ships is a code folder (a package whose ties target code files).
    pub(crate) const fn is_code_folder(&self) -> bool {
        matches!(self.0, Shipment::CodeFolder(_))
    }

    /// What it places at its path, for [`fair_base::KeptFolder::refuses`].
    pub(crate) const fn deliverable_place(&self) -> DeliverablePlace<'_> {
        match &self.0 {
            Shipment::CodeFolder(dir) => DeliverablePlace::CodeFolder(dir),
            Shipment::HeadedFile(file) | Shipment::HeadedTarget(HeadedPath::File(file)) => {
                DeliverablePlace::File(file)
            }
            Shipment::PlainFolder(dir) | Shipment::HeadedTarget(HeadedPath::Folder(dir)) => {
                DeliverablePlace::PlainFolder(dir)
            }
        }
    }

    /// The repository entry where what it ships lies.
    pub(crate) fn entry(&self) -> RepoEntry {
        match &self.0 {
            Shipment::CodeFolder(dir)
            | Shipment::PlainFolder(dir)
            | Shipment::HeadedTarget(HeadedPath::Folder(dir)) => RepoEntry::Dir(dir.clone()),
            Shipment::HeadedFile(file) | Shipment::HeadedTarget(HeadedPath::File(file)) => {
                RepoEntry::File(file.clone())
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Is)]
#[is(on = Scope)]
enum ScopeHeld {
    /// Whole folders that hold deliverables of the kind it groups.
    #[is(built = "pub(crate)")]
    Grouping(GroupingScope),
    /// Parts of the design.
    #[is(built = "pub(crate)")]
    Covering(CoveringScope),
}

/// What a deliverable's scope holds, by its kind's scope rule, which reads it back alone ([`Scoping::of`]).
#[derive(Clone, Debug)]
pub struct Scope(ScopeHeld);

impl Scope {
    /// Whether it holds the folder `folder`: the one statement of it, which
    /// finding a deliverable's group, member and check owner read.
    pub(crate) fn holds(&self, folder: &FolderPath) -> bool {
        match &self.0 {
            ScopeHeld::Grouping(scope) => scope.folders().contains(folder),
            ScopeHeld::Covering(scope) => scope.parts().contains(&PartKey::Folder(folder.clone())),
        }
    }

    /// What it holds where it covers parts of the design.
    pub(crate) const fn covers(&self) -> Option<&CoveringScope> {
        match &self.0 {
            ScopeHeld::Covering(scope) => Some(scope),
            ScopeHeld::Grouping(_) => None,
        }
    }

    /// Where it stands among the scopes declared on one folder, for the
    /// owner of a check: a code package first, then a grouping deliverable,
    /// then any other covering deliverable.
    pub(crate) const fn order(&self, is_code_folder: bool) -> u8 {
        match self.0 {
            ScopeHeld::Covering(_) if is_code_folder => 0,
            ScopeHeld::Grouping(_) => 1,
            ScopeHeld::Covering(_) => 2,
        }
    }
}

/// Seals [`Form`]: how a form reads a deliverable's path, words it, and reads back what it ships.
pub trait Shipper: Sized {
    /// What a deliverable of this form ships whose path, from `design/`, is `written`: the one read of a deliverable's path by its form. `None` where the path climbs out of the repository or is not of the form.
    fn ships(self, written: &str) -> Option<Ships>;

    /// What a path of this form names, as a finding words it.
    ///
    /// # Errors
    /// The formatter fails.
    fn names(self, f: &mut fmt::Formatter<'_>) -> fmt::Result;

    /// What `ships` holds, read as this form ships it; none where it is of another form, which a deliverable of a kind of this form never holds.
    fn of(ships: &Ships) -> Option<&<Self as Form>::Ships>
    where
        Self: Form;
}

impl Shipper for CodeFolder {
    fn ships(self, written: &str) -> Option<Ships> {
        design()
            .resolve(written)
            .ok()
            .map(|dir| Ships(Shipment::CodeFolder(dir)))
    }

    fn names(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a folder")
    }

    fn of(ships: &Ships) -> Option<&RepoDir> {
        match &ships.0 {
            Shipment::CodeFolder(dir) => Some(dir),
            Shipment::HeadedFile(_) | Shipment::HeadedTarget(_) | Shipment::PlainFolder(_) => None,
        }
    }
}

impl Shipper for PlainFolder {
    fn ships(self, written: &str) -> Option<Ships> {
        design()
            .resolve(written)
            .ok()
            .map(|dir| Ships(Shipment::PlainFolder(dir)))
    }

    fn names(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a folder")
    }

    fn of(ships: &Ships) -> Option<&RepoDir> {
        match &ships.0 {
            Shipment::PlainFolder(dir) => Some(dir),
            Shipment::CodeFolder(_) | Shipment::HeadedFile(_) | Shipment::HeadedTarget(_) => None,
        }
    }
}

impl Shipper for HeadedFile {
    fn ships(self, written: &str) -> Option<Ships> {
        (design().resolve_file(written))
            .filter(|file| {
                (file.extension()).is_some_and(|ext| {
                    (self.extensions.iter()).any(|one| ext.eq_ignore_ascii_case(one.0))
                })
            })
            .map(|file| Ships(Shipment::HeadedFile(file)))
    }

    fn names(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ends: Vec<String> = (self.extensions.iter())
            .map(|ext| format!("`.{ext}`"))
            .collect();
        write!(f, "one file whose name ends in {}", ends.join(" or "))
    }

    fn of(ships: &Ships) -> Option<&RepoPath> {
        match &ships.0 {
            Shipment::HeadedFile(file) => Some(file),
            Shipment::CodeFolder(_) | Shipment::HeadedTarget(_) | Shipment::PlainFolder(_) => None,
        }
    }
}

impl Shipper for HeadedTarget {
    fn ships(self, written: &str) -> Option<Ships> {
        if written.ends_with('/') {
            return design()
                .resolve(written)
                .ok()
                .map(|dir| Ships(Shipment::HeadedTarget(HeadedPath::Folder(dir))));
        }
        if let Some(file) = design().resolve_file(written) {
            if let Some(ext) = file.extension() {
                return (self.extensions.iter())
                    .any(|one| ext.eq_ignore_ascii_case(one.0))
                    .then_some(Ships(Shipment::HeadedTarget(HeadedPath::File(file))));
            }
            return design()
                .resolve(written)
                .ok()
                .map(|dir| Ships(Shipment::HeadedTarget(HeadedPath::Folder(dir))));
        }
        design()
            .resolve(written)
            .ok()
            .map(|dir| Ships(Shipment::HeadedTarget(HeadedPath::Folder(dir))))
    }

    fn names(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ends: Vec<String> = (self.extensions.iter())
            .map(|ext| format!("`.{ext}`"))
            .collect();
        write!(
            f,
            "a folder or one file whose name ends in {}",
            ends.join(" or ")
        )
    }

    fn of(ships: &Ships) -> Option<&HeadedPath> {
        match &ships.0 {
            Shipment::HeadedTarget(path) => Some(path),
            Shipment::CodeFolder(_) | Shipment::HeadedFile(_) | Shipment::PlainFolder(_) => None,
        }
    }
}

/// What a deliverable's scope rule's record states, as the design writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatedScope {
    /// A grouping deliverable on its folder, with the members it names
    /// public, by their folders, and the declaration of the kind it groups.
    Grouping {
        /// The folder it is declared on.
        on: FolderPath,
        /// The members' folders.
        public: BTreeSet<FolderPath>,
        /// The declaration of its members' kind.
        of: &'static KindDecl<CodeFolder, Covering>,
    },
    /// What a covering deliverable may cover, and where it is declared.
    Covering {
        /// What it may cover.
        reach: DeliverReach,
        /// Where it is declared, and so what it covers.
        on: CoverOn,
        /// Whether its folder is the job's checkout's alone, untracked by git.
        ephemeral: bool,
    },
}

/// Where a covering deliverable is declared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoverOn {
    /// On its folder, as a folder attribute: it covers that folder.
    Folder(FolderPath),
    /// As a named value in a file of the folder: it covers what it names.
    Named {
        /// The folder of its file.
        folder: FolderPath,
        /// The parts it names.
        covers: BTreeSet<PartKey>,
    },
}

/// Seals [`Rule`]: what the `deliver` module states of a kind of the rule, and how the rule reads a deliverable's scope.
pub trait Scoping: Sized {
    /// What a deliverable's scope holds under the rule.
    type Scope: fmt::Debug + Send + Sync + 'static;

    /// The scope rule `deliver` writes a kind of the rule's record under, and which answers whether its deliverable may be a named value.
    const RULE: ScopeRule;

    /// The declaration of the kind it groups, none for a rule that groups none.
    fn groups(self) -> Option<&'static KindDecl<CodeFolder, Covering>>;

    /// What the record value `value` states of a deliverable's scope under this rule, declared on `folder`.
    ///
    /// # Errors
    /// A field the rule's record gives does not hold a value of its type.
    fn stated(
        self,
        value: &ReadDeliverable<'_>,
        folder: FolderPath,
    ) -> Result<StatedScope, UnreadDeliverable>;

    /// What `scope` holds, read under this rule; none where it is of another, which a deliverable of a kind of this rule never holds.
    fn of(scope: &Scope) -> Option<&Self::Scope>;
}

impl Scoping for Grouping {
    type Scope = GroupingScope;
    const RULE: ScopeRule = ScopeRule::Grouping;

    fn groups(self) -> Option<&'static KindDecl<CodeFolder, Covering>> {
        Some(self.of)
    }

    fn stated(
        self,
        value: &ReadDeliverable<'_>,
        folder: FolderPath,
    ) -> Result<StatedScope, UnreadDeliverable> {
        let public = value.set(value.roles.fields.grouping_public)?;
        let public = public
            .iter()
            .filter_map(|one| value.folders.folder_of(one))
            .collect();
        Ok(StatedScope::Grouping {
            on: folder,
            public,
            of: self.of,
        })
    }

    fn of(scope: &Scope) -> Option<&GroupingScope> {
        match &scope.0 {
            ScopeHeld::Grouping(scope) => Some(scope),
            ScopeHeld::Covering(_) => None,
        }
    }
}

impl Scoping for Covering {
    type Scope = CoveringScope;
    const RULE: ScopeRule = ScopeRule::Covering;

    fn groups(self) -> Option<&'static KindDecl<CodeFolder, Covering>> {
        None
    }

    fn stated(
        self,
        value: &ReadDeliverable<'_>,
        folder: FolderPath,
    ) -> Result<StatedScope, UnreadDeliverable> {
        let reach = value.field(value.roles.fields.covering_reach)?;
        let reach = (value.roles.reach.case_of(&reach)).map_err(|_| UnreadDeliverable::Field)?;
        let on = match value.on {
            DeclaredOn::Folder(_) => CoverOn::Folder(folder),
            DeclaredOn::Named(_) => {
                let covers = value.set(value.roles.fields.covering_covers)?;
                let covers = covers
                    .iter()
                    .filter_map(|one| value.parts.part(one))
                    .collect();
                CoverOn::Named { folder, covers }
            }
        };
        let ephemeral = (value
            .field(value.roles.fields.covering_ephemeral)?
            .raw()
            .as_bool())
        .ok_or(UnreadDeliverable::Field)?;
        Ok(StatedScope::Covering {
            reach,
            on,
            ephemeral,
        })
    }

    fn of(scope: &Scope) -> Option<&CoveringScope> {
        match &scope.0 {
            ScopeHeld::Covering(scope) => Some(scope),
            ScopeHeld::Grouping(_) => None,
        }
    }
}

/// Seals [`super::AnyDecl`]: what the language reads of any declaration.
pub trait Declaration {
    /// Its name.
    fn name(&self) -> &KindName;

    /// Its own fields.
    fn fields(&self) -> &'static [&'static KindField];

    /// The codes of the findings its layers state.
    fn codes(&self) -> &'static [&'static DeclaredCode];

    /// What a deliverable of it ships whose path is `written`, read by its form ([`Shipper::ships`]).
    fn ships(&self, written: &str) -> Option<Ships>;

    /// What a path of its form names, as a finding words it.
    ///
    /// # Errors
    /// The formatter fails.
    fn names(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result;

    /// Writes its record into `module`, by its scope rule ([`Scoping::RULE`]), with what a deliverable of it is.
    fn open<'m>(&self, module: &'m mut DeliverModule) -> KindRecord<'m>;

    /// Whether a deliverable of it may be a named value that names what it covers.
    fn named(&self) -> bool;

    /// The declaration of the kind it groups, for a grouping kind.
    fn groups(&self) -> Option<&'static KindDecl<CodeFolder, Covering>>;

    /// What `value` states of a deliverable's scope, read by its scope rule ([`Scoping::stated`]).
    ///
    /// # Errors
    /// A field its scope rule's record gives does not hold a value of its type.
    fn stated(
        &self,
        value: &ReadDeliverable<'_>,
        folder: FolderPath,
    ) -> Result<StatedScope, UnreadDeliverable>;

    /// It, to be read back as its own type.
    fn any(&self) -> &dyn Any;

    /// Whether `other`, read back as its own type, is it.
    fn same(&self, other: &dyn Any) -> bool;
}

impl<F: Form, R: Rule> Declaration for KindDecl<F, R> {
    fn name(&self) -> &KindName {
        &self.name
    }

    fn fields(&self) -> &'static [&'static KindField] {
        self.fields
    }

    fn codes(&self) -> &'static [&'static DeclaredCode] {
        self.codes
    }

    fn ships(&self, written: &str) -> Option<Ships> {
        self.form.ships(written)
    }

    fn names(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.form.names(f)
    }

    fn open<'m>(&self, module: &'m mut DeliverModule) -> KindRecord<'m> {
        module.record(self.name.name(), R::RULE, self.about)
    }

    fn named(&self) -> bool {
        R::RULE.named()
    }

    fn groups(&self) -> Option<&'static KindDecl<CodeFolder, Covering>> {
        self.scope.groups()
    }

    fn stated(
        &self,
        value: &ReadDeliverable<'_>,
        folder: FolderPath,
    ) -> Result<StatedScope, UnreadDeliverable> {
        self.scope.stated(value, folder)
    }

    fn any(&self) -> &dyn Any {
        self
    }

    fn same(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<KindDecl<F, R>>() == Some(self)
    }
}
