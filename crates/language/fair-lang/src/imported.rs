//! What a design rests on in a project it imports, and what the check of that
//! project finds on those parts alone.

use std::collections::BTreeSet;

use fair_base::{Name, NodeKey, NodePath};
use fair_check::GoalSelection;
use fair_lang_base::Span;
use fair_names::standard::EXTRA;
use fair_sema::model::declared::{Any, Declared, kind};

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
    /// what a proof over them may use where no line names it: each law of the
    /// design, and each rule that states what a function they reach with no
    /// body gives. Only the goals on those nodes are proved.
    ///
    /// # Errors
    /// A path of `paths` names no node of the design.
    pub fn findings_on(&self, paths: &BTreeSet<NodePath>) -> Result<Vec<Finding>, Error> {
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
        Ok(self.on_nodes(found.as_slice(), &reached))
    }
}
