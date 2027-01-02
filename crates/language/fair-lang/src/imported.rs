//! What a design rests on in a library it imports, the graph of mounted libraries,
//! and what the check of those libraries finds on the parts the design rests on.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Codes, Name, NodeKey, NodePath, Word as _};
use fair_check::GoalSelection;
use fair_lang_base::Span;
use fair_names::standard::EXTRA;
use fair_sema::model::declared::{Any, Declared, kind};

use super::{Design, DesignFiles, Error, Finding, NodeName};

/// The codes of the `imports` kind: what a design rests on in an imported library that does not stand.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "imports")]
pub(crate) enum ImportsCode {
    /// A failing finding in an imported library on a node the design rests on, or on what that node reads.
    #[codes(code = "broken", severity = Error)]
    Broken,
}

/// One imported library mounted under `extra.<name>`: its design files and the names of the libraries it imports in turn.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MountedLibrary {
    files: DesignFiles,
    imports: BTreeSet<Name>,
}

impl MountedLibrary {
    /// A mounted library holding `files` and directly importing `imports`.
    #[must_use]
    pub const fn new(files: DesignFiles, imports: BTreeSet<Name>) -> MountedLibrary {
        MountedLibrary { files, imports }
    }

    /// The `.fair` files and ids table of this library.
    #[must_use]
    pub const fn files(&self) -> &DesignFiles {
        &self.files
    }

    /// The names of the libraries this library directly imports.
    #[must_use]
    pub const fn imports(&self) -> &BTreeSet<Name> {
        &self.imports
    }
}

/// Every library a design imports, and every library those import in turn, each by its one name among them all.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Libraries(BTreeMap<Name, MountedLibrary>);

impl Libraries {
    /// No libraries.
    #[must_use]
    pub const fn new() -> Libraries {
        Libraries(BTreeMap::new())
    }

    /// Adds or replaces the library named `name`, with its `files` and the names of the libraries it directly imports.
    pub fn insert(&mut self, name: Name, files: DesignFiles, imports: BTreeSet<Name>) {
        self.0.insert(name, MountedLibrary::new(files, imports));
    }

    /// Whether no library is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How many libraries are held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// The name of every library, in order.
    pub fn names(&self) -> impl Iterator<Item = &Name> {
        self.0.keys()
    }

    /// The files of every library, by its name.
    pub fn files(&self) -> impl Iterator<Item = (&Name, &DesignFiles)> {
        self.0.iter().map(|(name, one)| (name, &one.files))
    }

    /// The library named `name`, if present.
    #[must_use]
    pub fn get(&self, name: &Name) -> Option<&MountedLibrary> {
        self.0.get(name)
    }

    /// The names of the libraries `name` imports, and of those they import in turn.
    pub(crate) fn below(&self, name: &Name) -> BTreeSet<&Name> {
        let Some(of) = self.0.get(name) else {
            return BTreeSet::new();
        };
        let mut found = BTreeSet::new();
        let mut ahead: Vec<&Name> = of.imports.iter().collect();
        while let Some(next) = ahead.pop() {
            if let Some((next, one)) = self.0.get_key_value(next)
                && found.insert(next)
            {
                ahead.extend(&one.imports);
            }
        }
        found
    }

    /// A [`Libraries`] holding only the libraries that `name` transitively imports.
    pub(crate) fn below_subset(&self, name: &Name) -> Libraries {
        let below = self.below(name);
        Libraries(
            self.0
                .iter()
                .filter(|(k, _)| below.contains(k))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        )
    }

    /// Every library name ordered so each importer comes before the libraries it imports.
    fn importers_first(&self) -> Vec<&Name> {
        fn visit<'a>(
            all: &'a BTreeMap<Name, MountedLibrary>,
            name: &'a Name,
            visited: &mut BTreeSet<&'a Name>,
            post: &mut Vec<&'a Name>,
        ) {
            if !visited.insert(name) {
                return;
            }
            if let Some(lib) = all.get(name) {
                for dep in &lib.imports {
                    if let Some((dep, _)) = all.get_key_value(dep) {
                        visit(all, dep, visited, post);
                    }
                }
            }
            post.push(name);
        }
        let mut visited = BTreeSet::new();
        let mut post = Vec::with_capacity(self.0.len());
        for name in self.0.keys() {
            visit(&self.0, name, &mut visited, &mut post);
        }
        post.reverse();
        post
    }
}

/// Extracts the `NodePath` within `project` if `named` is a declaration mounted under `extra.<project>`.
fn imported_path(named: Declared<'_, Any>, project: &Name) -> Option<NodePath> {
    let mut at = named;
    at.as_kind::<kind::Module>().is_none().then_some(())?;
    while let Some(above) = at.above()
        && above.as_kind::<kind::Module>().is_none()
    {
        at = above;
    }
    let path = at.path();
    let [_, extra, mounted, within @ .., last] = path.steps() else {
        return None;
    };
    (at.at_design().is_none() && extra.as_str() == EXTRA && mounted == project)
        .then(|| NodePath::under(within.iter().cloned(), last.clone()))
}

impl Design {
    /// The nodes this design's files name in the project mounted under
    /// `extra.PROJECT`, by their paths from that project's top. A member is
    /// given as the folder's own node that holds it.
    #[must_use]
    pub fn rests_on(&self, project: &Name) -> BTreeSet<NodePath> {
        let model = self.modelled();
        (model.names_written())
            .filter_map(|(named, _)| imported_path(named, project))
            .collect()
    }

    /// The nodes in `extra.PROJECT` named within the keyed nodes `keys` of this design.
    fn rests_on_within(&self, keys: &BTreeSet<NodeKey>, project: &Name) -> BTreeSet<NodePath> {
        if keys.is_empty() {
            return BTreeSet::new();
        }
        let model = self.modelled();
        let keyed = self.keyed();
        (model.names_written())
            .filter_map(|(named, site)| {
                let owner = keyed.keyed_around(model.span(site.node))?;
                keys.contains(&owner)
                    .then(|| imported_path(named, project))?
            })
            .collect()
    }

    /// The findings on the nodes `paths` name and on what those read, and on
    /// what a proof over them may use where no line names it: each law of the
    /// design, and each rule that states what a function they reach with no
    /// body gives. Only the goals on those nodes are proved.
    ///
    /// # Errors
    /// A path of `paths` names no node of the design.
    pub fn findings_on(&self, paths: &BTreeSet<NodePath>) -> Result<Vec<Finding>, Error> {
        Ok(self.findings_and_reached_on(paths)?.0)
    }

    /// As [`Design::findings_on`], also returning the set of reached node keys in this design.
    fn findings_and_reached_on(
        &self,
        paths: &BTreeSet<NodePath>,
    ) -> Result<(Vec<Finding>, BTreeSet<NodeKey>), Error> {
        let model = self.modelled();
        let keyed = self.keyed();
        let key_of = |of: Declared<'_, Any>| keyed.key_of(of.at()?);
        let mut keys: BTreeSet<NodeKey> = (model.declared_by_design::<kind::Fn>())
            .filter(Declared::is_law)
            .filter_map(|law| key_of(law.any()))
            .collect();
        for path in paths {
            keys.insert(self.resolve(&NodeName::written(path))?);
        }
        let reach = |keys: &BTreeSet<NodeKey>| {
            (self.uses()).reached(keys.iter().flat_map(|key| self.under(*key)))
        };
        let mut stated: Vec<(NodeKey, Vec<Option<NodeKey>>)> = (model
            .declared_by_design::<kind::Rule>())
        .filter(|rule| rule.stated_law().is_some())
        .filter_map(|rule| {
            let open = rule.reads_open().into_iter().map(key_of).collect();
            Some((key_of(rule.any())?, open))
        })
        .collect();
        let mut reached = reach(&keys);
        loop {
            // An op with no key of its own may be one they reach.
            let given = |open: &Option<NodeKey>| open.is_none_or(|key| reached.contains(&key));
            let (now, later): (Vec<_>, Vec<_>) =
                (stated.into_iter()).partition(|(_, open)| open.iter().any(given));
            if now.is_empty() {
                break;
            }
            keys.extend(now.into_iter().map(|(rule, _)| rule));
            stated = later;
            reached = reach(&keys);
        }
        if reached.is_empty() {
            return Ok((Vec::new(), reached));
        }
        let spans: BTreeSet<Span> = (self.files().paths())
            .flat_map(|path| keyed.outline_in(path))
            .filter(|node| {
                keyed
                    .key_at(node.at())
                    .is_some_and(|key| reached.contains(&key))
            })
            .flat_map(|node| node.own_spans().iter().copied())
            .collect();
        let selection = GoalSelection::PlacesOnly(spans);
        let [found] = Design::findings_selected([(self, &selection)]);
        Ok((self.on_nodes(found.as_slice(), &reached), reached))
    }

    /// An `imports.broken` error for each failing finding in a mounted library on a node
    /// this design rests on, or on what that node reads (including transitively across libraries),
    /// and on laws of mounted libraries.
    pub(crate) fn import_findings(&self) -> Vec<Finding> {
        let libraries = self.std().libraries();
        if libraries.is_empty() || self.has_version_mismatch() {
            return Vec::new();
        }
        let home = self.files().home();
        let order = libraries.importers_first();
        let mut findings = Vec::new();
        let mut loaded: BTreeMap<&Name, Design> = BTreeMap::new();
        for &name in &order {
            let Some(one) = libraries.get(name) else {
                continue;
            };
            let below = libraries.below_subset(name);
            match self.std().with_libraries(&below) {
                Ok(sub_std) => {
                    loaded.insert(name, Design::load(&sub_std, one.files().clone()));
                }
                Err(why) => {
                    findings.push(Finding::import_broken(home, name, "load", &why.to_string()));
                }
            }
        }
        let mut needed: BTreeMap<&Name, BTreeSet<NodePath>> = order
            .iter()
            .map(|&name| (name, self.rests_on(name)))
            .collect();
        for &name in &order {
            let Some(project) = loaded.get(name) else {
                continue;
            };
            let paths = needed.get(name).cloned().unwrap_or_default();
            match project.findings_and_reached_on(&paths) {
                Ok((on, reached)) => {
                    for one in &on {
                        if one.severity().fails() {
                            findings.push(Finding::import_broken(
                                home,
                                name,
                                &one.key().word().to_string(),
                                &one.to_string(),
                            ));
                        }
                    }
                    for dep in libraries.below(name) {
                        if let Some(target) = needed.get_mut(dep) {
                            target.extend(project.rests_on_within(&reached, dep));
                        }
                    }
                }
                Err(why) => {
                    findings.push(Finding::import_broken(
                        home,
                        name,
                        "resolve",
                        &why.to_string(),
                    ));
                    for dep in libraries.below(name) {
                        if let Some(target) = needed.get_mut(dep) {
                            target.extend(project.rests_on(dep));
                        }
                    }
                }
            }
        }
        findings
    }
}
