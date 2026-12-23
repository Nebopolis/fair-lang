//! What a design rests on in a project it imports, and what the check of that
//! project finds on those parts alone.

use std::collections::BTreeSet;

use fair_base::{Name, NodeKey, NodePath};
use fair_check::GoalSelection;
use fair_lang_base::Span;
use fair_names::standard::EXTRA;
use fair_sema::model::declared::{Declared, kind};

use super::{Design, Error, Finding, NodeName};

impl Design {
    /// The nodes this design's files name in the project mounted under
    /// `extra.PROJECT`, by their paths from that project's top. A member is
    /// given as the folder's own node that holds it.
    #[must_use]
    pub fn rests_on(&self, project: &Name) -> BTreeSet<NodePath> {
        let model = self.modelled();
        (model.names_written())
            .filter_map(|(named, _)| {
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
            })
            .collect()
    }

    /// The findings on the nodes `paths` name and on what those read, and on
    /// each law of the design, which a proof may use where no line names it.
    /// Only the goals on those nodes are proved.
    ///
    /// # Errors
    /// A path of `paths` names no node of the design.
    pub fn findings_on(&self, paths: &BTreeSet<NodePath>) -> Result<Vec<Finding>, Error> {
        let model = self.modelled();
        let laws = (model.declared_by_design::<kind::Fn>())
            .filter(Declared::is_law)
            .map(Declared::any);
        let stated = (model.declared_by_design::<kind::Rule>())
            .filter(|rule| rule.stated_law().is_some())
            .map(Declared::any);
        let mut keys: BTreeSet<NodeKey> = (laws.chain(stated))
            .filter_map(|law| self.keyed().key_of(law.at()?))
            .collect();
        for path in paths {
            keys.insert(self.resolve(&NodeName::written(path))?);
        }
        let reached = (self.uses()).reached(keys.into_iter().flat_map(|key| self.under(key)));
        let keyed = self.keyed();
        let spans: BTreeSet<Span> = (self.files().paths())
            .flat_map(|path| keyed.outline_in(path))
            .filter(|node| {
                keyed
                    .key_at(node.at())
                    .is_some_and(|key| reached.contains(&key))
            })
            .flat_map(|node| node.own_spans().iter().copied())
            .collect();
        let found = self.findings_selected(&GoalSelection::PlacesOnly(spans));
        Ok(self.on_nodes(found.as_slice(), &reached))
    }
}
