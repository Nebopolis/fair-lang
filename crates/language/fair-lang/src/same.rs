//! Which nodes a change of a design leaves saying what they said.
//!
//! A changed node says the same where its old text, with each name written as
//! its node is named now, is its new text. Where only its expressions differ,
//! its old text is put beside the new under a fresh name in a design of the
//! two, and the check is asked whether they are equal for every input.
//! Whatever it does not show is left to a person.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::{self, Write as _};
use std::num::NonZeroU64;
use std::ops::Range;

use fair_base::{DesignPath, FolderPath, Name, NodeKey, TextFile};
use fair_edit::{NodePart, OutlineAt, Part};
use fair_form::Format as _;
use fair_lang_base::{FileId, Span};
use fair_names::symbols::forms::FormLocal;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_syntax::{NodeRef, PartKind, Says, SaysBy, SaysParam, pieces};

use crate::error::Compares;
use crate::uses::Use;
use crate::{Design, DesignText, Error, NodeName, ProverLimits, RowOutcome};

/// What a change leaves of what a changed node said.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Sameness {
    /// Its text is as it was, but for the names of the nodes it names.
    Respelled,
    /// The check shows that it says the same for every input.
    Shown,
    /// Only the new design holds it.
    New,
    /// Only the old design holds it.
    Gone,
    /// It may say something else, for this reason.
    Look(String),
}

impl Sameness {
    /// Whether the node says what it said.
    #[must_use]
    pub const fn is_same(&self) -> bool {
        match self {
            Sameness::Respelled | Sameness::Shown => true,
            Sameness::New | Sameness::Gone | Sameness::Look(_) => false,
        }
    }
}

/// A node a change reached, with what the change leaves of what it said.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SameNode {
    /// Its key.
    pub key: NodeKey,
    /// Its name, in the design that holds it, the new one first.
    pub name: NodeName,
    /// What the change leaves of what it said.
    pub is: Sameness,
    /// Whether it is new or gone and says nothing but through the nodes that
    /// read it: a private function or const with a body and no `via` attribute,
    /// or a case line of one. The design says no more for a new one and no less
    /// for a gone one, where each node that stands says what it said.
    pub is_helper: bool,
}

impl fmt::Display for SameNode {
    /// `same NODE: how`, `new NODE`, `gone NODE`, or `look NODE: why`, with a
    /// helper that is new or gone said to be one.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = self.name.cited();
        match &self.is {
            Sameness::Respelled => write!(f, "same {name}: only names in it changed"),
            Sameness::Shown => write!(f, "same {name}: shown equal for every input"),
            Sameness::New if self.is_helper => write!(f, "new {name}: a helper"),
            Sameness::Gone if self.is_helper => write!(f, "gone {name}: a helper"),
            Sameness::New => write!(f, "new {name}"),
            Sameness::Gone => write!(f, "gone {name}"),
            Sameness::Look(why) => write!(f, "look {name}: {why}"),
        }
    }
}

impl Design {
    /// What the change from `before` to this design leaves of what each node
    /// said whose own lines changed, or a name in them stands for something
    /// else, or that only one of the two holds. A node
    /// with no row in this design's ids table is followed from `before` as
    /// [`Design::fmt`] follows it.
    ///
    /// # Errors
    /// `before` holds a node its ids table has no row of, a node of either has
    /// its row in doubt, a file does not read, or std lacks a declaration the checks read.
    pub fn sameness(&self, before: &Design) -> Result<Vec<SameNode>, Error> {
        if !before.minted(None)?.is_empty() {
            return Err(Error(crate::error::Failed::BaseNotKeyed));
        }
        match self.keyed_whole(Some(before))? {
            Some(keyed) => keyed.sameness_of_keyed(before),
            None => self.sameness_of_keyed(before),
        }
    }

    fn sameness_of_keyed(&self, before: &Design) -> Result<Vec<SameNode>, Error> {
        for (design, of) in [(before, Compares::Before), (self, Compares::After)] {
            if design.keyed().has_doubt() {
                return Err(Error(crate::error::Failed::RowsInDoubt(of)));
            }
        }
        let changed = changed_keys(before, self);
        let mut owners: BTreeMap<NodeKey, Vec<NodeKey>> = BTreeMap::new();
        for key in changed {
            owners
                .entry(owner_of(before, self, key))
                .or_default()
                .push(key);
        }
        let old = Old::new(before, self);
        let mut out: BTreeMap<NodeKey, Sameness> = BTreeMap::new();
        let mut asked: Vec<Asked> = Vec::new();
        for (owner, keys) in owners {
            match old.compare(owner, asked.len()) {
                Compared::Is(is) => out.extend(keys.into_iter().map(|key| (key, is.clone()))),
                Compared::Asks(claim) => asked.push(Asked { claim, keys }),
            }
        }
        for (keys, is) in self.answers(asked)? {
            out.extend(keys.into_iter().map(|key| (key, is.clone())));
        }
        Ok((out.into_iter())
            .filter_map(|(key, is)| {
                let node = self.node_part(key).or_else(|| before.node_part(key))?;
                let owner = owner_of(before, self, key);
                let is_helper = match is {
                    Sameness::New => self.is_helper(owner),
                    Sameness::Gone => before.is_helper(owner),
                    Sameness::Respelled | Sameness::Shown | Sameness::Look(_) => false,
                };
                Some(SameNode {
                    key,
                    name: node.name(),
                    is,
                    is_helper,
                })
            })
            .collect())
    }

    /// What the check says of each claim of `asked`, asked beside this
    /// design's own files.
    fn answers(&self, asked: Vec<Asked>) -> Result<Vec<(Vec<NodeKey>, Sameness)>, Error> {
        if asked.is_empty() {
            return Ok(Vec::new());
        }
        let mut files = self.files().clone();
        for one in &asked {
            if let Ok(text) = DesignText::read_bytes(one.claim.text.as_bytes()) {
                files.put(&TextFile::Fair(one.claim.path.clone()), text);
            }
        }
        let beside = self.load_again(files);
        let ids: BTreeSet<FileId> = (asked.iter())
            .flat_map(|one| beside.keyed().outline_in(&one.claim.path))
            .filter_map(|at| Some(at.span()?.file()))
            .collect();
        let limits = ProverLimits::defaults().with_work_budget(WORK_A_CLAIM);
        let each = beside.std().each();
        let checked =
            fair_check::check_profiled(&beside, limits, each, |span| ids.contains(&span.file()))
                .map_err(|why| Error(crate::error::Failed::Std(why)))?;
        let points = Points::of(&beside);
        let mut faults: BTreeMap<DesignPath, String> = BTreeMap::new();
        for found in checked.findings().map(|one| crate::found::finding(&one)) {
            // What becomes of a claim's own rules is in their rows.
            if found.severity().is_error()
                && found.key().place.as_unkeyed_rule().is_none()
                && let Some(path) = found.design_file().and_then(|file| file.as_fair())
            {
                let text = fair_base::Plainly(found.text()).to_string();
                faults.entry(path.clone()).or_insert(text);
            }
        }
        let mut rows: BTreeMap<DesignPath, Vec<crate::LedgerRow>> = BTreeMap::new();
        for row in checked.rows().map(|row| crate::found::row(&row)) {
            if let Some(path) = row.design_file().and_then(|file| file.as_fair()) {
                rows.entry(path.clone()).or_default().push(row);
            }
        }
        Ok((asked.into_iter())
            .map(|one| {
                let rows = rows.get(&one.claim.path).map_or(&[][..], Vec::as_slice);
                let nth = |row: &crate::LedgerRow| row.place.as_unkeyed_rule();
                let is_claimed = rows.iter().any(|row| nth(row) == Some(1));
                let is_shown = |at: u32| {
                    (rows.iter()).any(|row| nth(row) == Some(at) && row.outcome().is_shown())
                };
                let rests =
                    (rows.iter()).any(|row| nth(row) == Some(1) && !row.assumed().is_empty());
                let (never, alone) = (is_shown(2), is_shown(3));
                let rows = rows
                    .iter()
                    .filter(|row| nth(row).is_none_or(|nth| nth == 1));
                let rows: Vec<&crate::LedgerRow> = rows.collect();
                let unshown = rows.iter().find(|row| !row.outcome().is_shown());
                let is = match unshown {
                    None if is_claimed && never => {
                        Sameness::Look("the design contradicts itself about what it reads".into())
                    }
                    None if is_claimed && rests => {
                        Sameness::Look("it is the same only by what the design assumes".into())
                    }
                    None if is_claimed && alone => {
                        // Two rules that always hold are equal whatever each says.
                        Sameness::Look("it holds as it did, and may promise something else".into())
                    }
                    None if is_claimed && !one.claim.reads_as_before(&beside, &points) => {
                        Sameness::Look("a name in it now stands for something else in it".into())
                    }
                    None if is_claimed => Sameness::Shown,
                    Some(row) if row.outcome() == RowOutcome::Breaks => {
                        let why = row.reason().map(|why| fair_base::Plainly(why).to_string());
                        Sameness::Look(one.claim.differs(&why.unwrap_or_default()))
                    }
                    _ => Sameness::Look(faults.remove(&one.claim.path).map_or_else(
                        || {
                            let why = unshown.and_then(|row| row.reason());
                            let why = why.map(|why| fair_base::Plainly(why).to_string());
                            format!(
                                "not decided whether it says the same: {}",
                                why.as_deref().unwrap_or("the check did not ask")
                            )
                        },
                        |fault| format!("its old text does not read beside the new: {fault}"),
                    )),
                };
                (one.keys, is)
            })
            .collect())
    }
}

/// The most work the check spends on each goal of a claim. A rewrite that says
/// the same shows early or not at all, and an edit waits for the answer.
const WORK_A_CLAIM: NonZeroU64 = match NonZeroU64::new(ProverLimits::DEFAULT_WORK_BUDGET / 10) {
    Some(work) => work,
    None => NonZeroU64::MIN,
};

/// One claim to ask of the check, and the changed nodes it answers for.
struct Asked {
    claim: Stated,
    keys: Vec<NodeKey>,
}

/// The file that states a claim.
struct Stated {
    nth: usize,
    path: DesignPath,
    text: String,
    /// Each part of the text that is of the old design, with what its names
    /// stood for there that the new design holds too.
    old: Vec<(Range<usize>, Vec<Stands>)>,
}

impl Stated {
    /// Whether each name of the old design stands in `beside`, which holds this
    /// file, for what it stood for.
    fn reads_as_before(&self, beside: &Design, points: &Points) -> bool {
        let mut at = beside.keyed().outline_in(&self.path);
        let Some(file) = at.find_map(|at| Some(at.span()?.file())) else {
            return false;
        };
        self.old.iter().all(|(part, stood)| {
            let byte = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
            let span = Span::between(file, byte(part.start), byte(part.end));
            points.declared(span) == *stood
        })
    }

    /// The words `why` of a break of the claim, in the names of the node.
    fn differs(&self, why: &str) -> String {
        let folder: Vec<String> = (self.path.folder().names().iter())
            .map(ToString::to_string)
            .collect();
        let all = format!("{}.same_all_{}", folder.join("."), self.nth);
        let why = why.replace(&format!("`{all}` breaks it for "), "");
        let why = why.replace(&format!("{all}."), "");
        let why = why.replace(", where it gives false", "");
        let why = why.replace(&format!("`{GIVEN}`"), "what it gives");
        let why = why.replace(&format!("`{ASKED}`"), "`self`");
        if why.trim().is_empty() {
            "it says something else".to_owned()
        } else {
            format!("it says something else where {}", why.trim())
        }
    }
}

enum Compared {
    Is(Sameness),
    Asks(Stated),
}

/// Names to spell otherwise in a text, by where each starts, with where it ends.
type Respelled = BTreeMap<u32, (u32, String)>;

/// What a name written in a design stands for.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Stands {
    /// This node, or a member of this type.
    Node(NodeKey),
    /// This declaration of std.
    Std(NodeRef),
    /// A name a function, op or rule has for what is taken or given.
    Taken(Option<NodeKey>),
}

/// The name a claim gives the value an op is asked of, which the op reads as `self`.
const ASKED: &str = "same_self";

/// The name a claim gives what a function gives, which its rules read as
/// `result` and its contract as `self`.
const GIVEN: &str = "same_given";

/// Each name of a design by where it starts.
struct Points {
    /// Where it ends and what it stands for.
    stands: BTreeMap<(FileId, u32), (u32, Stands)>,
    /// Where one ends that is a word the claim has a name for, and that name.
    words: BTreeMap<(FileId, u32), (u32, &'static str)>,
}

impl Stands {
    /// What `one`, a name `design` writes, stands for.
    fn of(design: &Design, one: &Use) -> Stands {
        let takes = |key: NodeKey| {
            (design.node_part(key)).is_some_and(|part| {
                matches!(part.kind, PartKind::Fn | PartKind::Op | PartKind::Rule)
            }) && design.name_of(key).as_ref() != Some(&one.written)
        };
        match one.to {
            None => (one.names.filter(|names| names.file.is_std()))
                .map_or(Stands::Taken(None), Stands::Std),
            Some(key) if takes(key) => Stands::Taken(Some(key)),
            Some(key) => Stands::Node(key),
        }
    }
}

impl Points {
    fn of(design: &Design) -> Points {
        let model = design.modelled();
        let stands = design.uses().all().iter().map(|one| {
            let span = model.span(one.node);
            let stands = Stands::of(design, one);
            ((span.file(), span.start()), (span.end(), stands))
        });
        let words = model.names_written().filter_map(|(named, is)| {
            let span = model.span(is.node);
            let name = Points::word(design, named, span)?;
            Some(((span.file(), span.start()), (span.end(), name)))
        });
        Points {
            stands: stands.collect(),
            words: words.collect(),
        }
    }

    /// The name a claim has for `named`, which the word at `at` names, where it
    /// is the receiver of an op or what a function gives. The `self` of any
    /// other `where` is neither: the `where` binds it in the claim too.
    fn word(design: &Design, named: Declared<'_, Any>, at: Span) -> Option<&'static str> {
        let word = FormLocal::reserved(named.name())?;
        if named.as_kind::<kind::Param>().is_some() {
            return Some(ASKED);
        }
        let form = named.as_kind::<kind::FormName>()?;
        let model = design.modelled();
        let gives = match word {
            FormLocal::Result => true,
            FormLocal::SelfValue => {
                let bound = model.signed().names().symbols().at(form.id());
                let within = design.says(design.keyed().keyed_around(at)?)?;
                matches!(within.by, SaysBy::Member { refine: Some(refine), .. } if refine == model.span(bound))
            }
            FormLocal::Input(_) | FormLocal::Answer | FormLocal::This | FormLocal::Instance => {
                false
            }
        };
        gives.then_some(GIVEN)
    }

    /// Each word over `span` that a claim has a name for, by that name.
    fn named(&self, span: Span) -> Respelled {
        let (from, to) = ((span.file(), span.start()), (span.file(), span.end()));
        let each = self.words.range(from..to);
        each.map(|(&(_, start), (end, name))| (start, (*end, (*name).to_owned())))
            .collect()
    }

    /// What the names over `span` stand for, in order.
    fn over(&self, span: Span) -> impl Iterator<Item = Stands> + '_ {
        let (from, to) = ((span.file(), span.start()), (span.file(), span.end()));
        let each = self.stands.range(from..to);
        each.map(|(_, (_, stands))| *stands)
    }

    /// Each name over `span` that stands for the node `key`, as `own` spells it,
    /// and each word a claim has a name for.
    fn respelled(&self, span: Span, own: Option<&(NodeKey, String)>) -> Respelled {
        let (from, to) = ((span.file(), span.start()), (span.file(), span.end()));
        let own = own.into_iter().flat_map(|(key, name)| {
            (self.stands.range(from..to))
                .filter(|(_, (_, stands))| *stands == Stands::Node(*key))
                .map(|(&(_, start), (end, _))| (start, (*end, name.clone())))
        });
        let mut names = self.named(span);
        names.extend(own);
        names
    }

    /// What the names over `span` stand for, but for what is taken or given, in
    /// one order wherever they are written.
    fn declared(&self, span: Span) -> Vec<Stands> {
        let of = self
            .over(span)
            .filter(|stands| !matches!(stands, Stands::Taken(_)));
        let mut of: Vec<Stands> = of.collect();
        of.sort();
        of
    }
}

/// Why the old and the new of a node are not put to the check.
type Unasked = String;

/// The nodes both designs hold with a name in their own lines that stands for
/// something else in the one than in the other, though it may be written alike:
/// a `use` line brings it from another folder now, or another node took it. A
/// node whose names are other ones or more is among them too.
pub(crate) fn read_anew(before: &Design, after: &Design) -> BTreeSet<NodeKey> {
    let read = |design: &Design| {
        let mut read: BTreeMap<NodeKey, Vec<Stands>> = BTreeMap::new();
        for one in design.uses().all() {
            if let Some(within) = one.within {
                let stands = Stands::of(design, one);
                read.entry(within).or_default().push(stands);
            }
        }
        read
    };
    let (was, now) = (read(before), read(after));
    (was.keys().chain(now.keys()))
        .filter(|key| was.get(key) != now.get(key))
        .filter(|key| before.node_part(**key).is_some() && after.node_part(**key).is_some())
        .copied()
        .collect()
}

/// The nodes whose own lines differ between the two or are [`read_anew`], or
/// that only one holds.
pub(crate) fn changed_keys(before: &Design, after: &Design) -> BTreeSet<NodeKey> {
    let digests = |design: &Design| -> BTreeMap<NodeKey, fair_base::Digest> {
        (design.parts().iter())
            .filter_map(|part| Some((part.as_node()?.key, part.digest)))
            .collect()
    };
    let (was, now) = (digests(before), digests(after));
    let mut changed = read_anew(before, after);
    let written = was.keys().chain(now.keys());
    changed.extend(written.filter(|key| was.get(key) != now.get(key)));
    changed
}

/// The node whose sameness answers for `key`: the function or op a case line
/// stands under, else itself.
fn owner_of(before: &Design, after: &Design, key: NodeKey) -> NodeKey {
    let mut key = key;
    while let Some(node) = after.node_part(key).or_else(|| before.node_part(key))
        && node.kind == PartKind::Case
        && let Some(above) = node.parent
        && [after, before]
            .iter()
            .filter_map(|design| design.node_part(above))
            .any(|above| matches!(above.kind, PartKind::Fn | PartKind::Op | PartKind::Case))
    {
        key = above;
    }
    key
}

impl Design {
    /// Whether `key` is a private function or const with a body and no `via`
    /// attribute, which says nothing but through the nodes that read it.
    fn is_helper(&self, key: NodeKey) -> bool {
        let is_kind = (self.node_part(key))
            .is_some_and(|node| matches!(node.kind, PartKind::Fn | PartKind::Const));
        let has_body = |says: Says| matches!(says.by, SaysBy::Value(_) | SaysBy::Cases);
        is_kind
            && !self.node_is_pub(key)
            && self.says(key).is_some_and(has_body)
            && (self.declared(key)).is_some_and(|declared| declared.attrs().next().is_none())
            && self.node_via_attributes(key).is_empty()
    }

    pub(crate) fn node_part(&self, key: NodeKey) -> Option<&NodePart> {
        self.part(&fair_base::PartKey::Section(key))
            .and_then(Part::as_node)
    }

    fn says(&self, key: NodeKey) -> Option<Says> {
        self.keyed().parsed().says(self.uses().node(key)?)
    }

    fn name_of(&self, key: NodeKey) -> Option<Name> {
        Some(self.node_part(key)?.label.path()?.last().clone())
    }

    /// The case lines right under `key`, in order.
    fn cases_of(&self, key: NodeKey) -> Vec<OutlineAt<'_>> {
        let Some(of) = self.keyed().outline_of(key) else {
            return Vec::new();
        };
        (self.keyed().outline_in(of.file()))
            .filter(|at| at.node().kind == PartKind::Case)
            .filter(|at| at.above().is_some_and(|above| above.at() == of.at()))
            .collect()
    }
}

/// What a name of the old design is written as beside the new one.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Now {
    /// This name.
    Named(Name),
    /// The new design holds no such node.
    Gone(NodeKey),
}

/// The old design, read with each name as its node is named now.
struct Old<'d> {
    before: &'d Design,
    after: &'d Design,
    /// Each name the old design writes of a node that is named otherwise now
    /// or is gone, by where it starts, with where it ends.
    swaps: BTreeMap<(FileId, u32), (u32, Now)>,
    /// The bare names of nodes at the top of a folder, by where each starts.
    tops: BTreeMap<(FileId, u32), NodeKey>,
    was_at: Points,
    now_at: Points,
    /// What each member a node declares under another name now is named, by
    /// the node and the name it had.
    members: RefCell<BTreeMap<NodeKey, BTreeMap<Name, Name>>>,
}

impl<'d> Old<'d> {
    fn new(before: &'d Design, after: &'d Design) -> Old<'d> {
        let mut old = Old {
            before,
            after,
            swaps: BTreeMap::new(),
            tops: BTreeMap::new(),
            was_at: Points::of(before),
            now_at: Points::of(after),
            members: RefCell::default(),
        };
        let model = before.modelled();
        let mut swaps = BTreeMap::new();
        let mut tops = BTreeMap::new();
        for one in before.uses().all() {
            let span = model.span(one.node);
            let at = (span.file(), span.start());
            let Some(to) = one.to else {
                continue;
            };
            let names_node = one.names.is_some() && one.names == before.uses().node(to);
            if names_node && one.node.slot.of::<Name>().is_some() {
                tops.insert(at, to);
            }
            let now = if after.node_part(to).is_none() {
                // What a gone node declares for itself stays as its own text writes it.
                if !names_node && one.within.is_some_and(|at| before.under(to).contains(&at)) {
                    continue;
                }
                Now::Gone(to)
            } else if names_node {
                match after.name_of(to) {
                    Some(name) => Now::Named(name),
                    None => continue,
                }
            } else {
                match old.member(to, &one.written) {
                    Some(name) => Now::Named(name),
                    None => continue,
                }
            };
            if now != Now::Named(one.written.clone()) {
                swaps.insert(at, (span.end(), now));
            }
        }
        old.swaps = swaps;
        old.tops = tops;
        old
    }

    /// What `member` of the node `of` is named now, where the node declares as
    /// many members as it did and this one's name alone is gone: the new one at
    /// its place.
    fn member(&self, of: NodeKey, member: &Name) -> Option<Name> {
        let mut members = self.members.borrow_mut();
        let renamed = members.entry(of).or_insert_with(|| {
            let declared = |design: &Design| -> Vec<Name> {
                let uses = design.uses();
                let holder = uses.node(of);
                (uses.all().iter())
                    .filter(|one| one.declares && one.to == Some(of) && one.names != holder)
                    .map(|one| one.written.clone())
                    .collect()
            };
            let (was, now) = (declared(self.before), declared(self.after));
            if was.len() != now.len() {
                return BTreeMap::new();
            }
            let mut renamed = (was.iter().zip(&now))
                .filter(|(from, to)| !now.contains(from) && !was.contains(to));
            // Two at once may have changed places.
            match (renamed.next(), renamed.next()) {
                (Some((from, to)), None) => [(from.clone(), to.clone())].into(),
                _ => BTreeMap::new(),
            }
        });
        renamed.get(member).cloned()
    }

    /// What the old `key` states, with each name it takes something by as it is now.
    fn said(&self, key: NodeKey) -> Option<Says> {
        let mut says = self.before.says(key)?;
        let params = says.params.iter_mut().map(|param| &mut param.name);
        for name in params.chain(&mut says.types) {
            if let Some(now) = self.member(key, name) {
                *name = now;
            }
        }
        Some(says)
    }

    /// The old text over `span` with each name as it is now, a gone node's as
    /// `gone` names it and one of the node `own` names as it spells it.
    fn text(
        &self,
        span: Span,
        own: Option<&(NodeKey, String)>,
        gone: &mut dyn FnMut(NodeKey) -> Result<String, Unasked>,
    ) -> Result<String, Unasked> {
        let mut names = Respelled::new();
        let from = (span.file(), span.start());
        let to = (span.file(), span.end());
        for (&(_, start), (end, now)) in self.swaps.range(from..to) {
            let name = match now {
                Now::Named(name) => format!("`{name}`"),
                Now::Gone(key) => gone(*key)?,
            };
            names.insert(start, (*end, name));
        }
        names.extend(self.was_at.respelled(span, own));
        spelled(self.before, span, &names)
    }

    /// Whether `was`, spans of the old design, read as `now`, spans of the new
    /// one: the same text, however it is spaced or a name is quoted, with each
    /// name standing for the same node. Parentheses around a gap between two
    /// spans do not count.
    fn reads_alike(&self, was: &[Span], now: &[Span]) -> bool {
        let mut keep = |of: NodeKey| Ok(format!("{of:?}"));
        let (mut old, mut new) = (String::new(), String::new());
        for span in was {
            let Ok(text) = self.text(*span, None, &mut keep) else {
                return false;
            };
            old.push_str(&text);
            old.push_str(LEFT_OUT);
        }
        for span in now {
            let Ok(text) = self.new_text(*span) else {
                return false;
            };
            new.push_str(&text);
            new.push_str(LEFT_OUT);
        }
        let stood = was.iter().flat_map(|span| self.was_at.over(*span));
        let stands = now.iter().flat_map(|span| self.now_at.over(*span));
        (bare(&old) == bare(&new) || self.prints_alike(&old, &new)) && stood.eq(stands)
    }

    /// Whether `old` and `new`, each the own lines of a node under no other,
    /// are one text as the language prints them, which wraps a line by its
    /// length.
    fn prints_alike(&self, old: &str, new: &str) -> bool {
        let language = self.after.keyed().parsed().language();
        let printed = |text: &str| {
            let text = format!("# fair\n{}\n", text.trim_end_matches(LEFT_OUT));
            let id = self.after.keyed().parsed().sources().next()?.0;
            language.write(&language.read(id, &text)).ok()
        };
        printed(old).is_some_and(|old| Some(old) == printed(new))
    }

    /// Whether the old and the new own lines of `key` read alike, with what
    /// `blank` states left out.
    fn own_lines_alike(&self, key: NodeKey, blank: Option<(&Says, &Says)>) -> bool {
        let lines = |design: &Design, blank| {
            let of = design.keyed().outline_of(key)?;
            Some(without(of.own_spans(), blank))
        };
        let was = lines(self.before, blank.map(|(was, _)| was));
        let now = lines(self.after, blank.map(|(_, now)| now));
        (was.zip(now)).is_some_and(|(was, now)| self.reads_alike(&was, &now))
    }

    /// What the change leaves of what `key` said, or the claim that asks it.
    fn compare(&self, key: NodeKey, nth: usize) -> Compared {
        let look = |why: &str| Compared::Is(Sameness::Look(why.to_owned()));
        let (was, now) = (self.before.node_part(key), self.after.node_part(key));
        let (was, now) = match (was, now) {
            (Some(was), Some(now)) => (was, now),
            (None, _) => return Compared::Is(Sameness::New),
            (_, None) => return Compared::Is(Sameness::Gone),
        };
        if was.kind != now.kind {
            return look("it is another kind of node");
        }
        if self.renames_what_code_names(key, now) {
            return look("its name or a member's changed, which its code may carry");
        }
        if self.own_lines_alike(key, None) && self.cases_alike(key) {
            return Compared::Is(Sameness::Respelled);
        }
        match self.claim(key, now, nth) {
            Ok(claim) => Compared::Asks(claim),
            Err(why) => Compared::Is(Sameness::Look(why)),
        }
    }

    /// Whether the change renames what code goes by the name of: a node other
    /// folders or its own code read, or a member of a type. What a function
    /// takes, a rule, a section, and a function or const its own folder alone
    /// reads may be named anew.
    fn renames_what_code_names(&self, key: NodeKey, now: &NodePart) -> bool {
        let renamed = self.before.name_of(key) != self.after.name_of(key);
        match now.kind {
            PartKind::Rule | PartKind::Section => false,
            PartKind::Fn | PartKind::Const => {
                renamed
                    && [self.before, self.after]
                        .iter()
                        .any(|design| design.keyed().is_top_exported(key))
            }
            PartKind::Op => renamed,
            _ => (self.before.uses().within(key))
                .filter(|one| one.declares)
                .any(|one| {
                    let span = self.before.modelled().span(one.node);
                    self.swaps.contains_key(&(span.file(), span.start()))
                }),
        }
    }

    /// Whether the case lines under `key` read as they did.
    fn cases_alike(&self, key: NodeKey) -> bool {
        let (was, now) = (self.before.cases_of(key), self.after.cases_of(key));
        was.len() == now.len()
            && was.iter().zip(&now).all(|(was, now)| {
                (was.span().zip(now.span()))
                    .is_some_and(|(was, now)| self.reads_alike(&[was], &[now]))
            })
    }

    /// The file that claims that `key` says what it said.
    fn claim(&self, key: NodeKey, now: &NodePart, nth: usize) -> Result<Stated, Unasked> {
        let unread = || "its form is not one the check compares".to_owned();
        let was = self.said(key).ok_or_else(unread)?;
        let says = self.after.says(key).ok_or_else(unread)?;
        if was.params.len() != says.params.len() || !self.own_lines_alike(key, Some((&was, &says)))
        {
            return Err("more of it changed than its expressions".to_owned());
        }
        let file = self
            .after
            .keyed()
            .outline_of(key)
            .ok_or_else(unread)?
            .file();
        let mut claim = Claim::new(self, file, nth);
        let name = self.after.name_of(key).ok_or_else(unread)?;
        let above = now.parent;
        match (now.kind, was.by, says.by) {
            (
                PartKind::Fn | PartKind::Op | PartKind::Const,
                SaysBy::Value(_) | SaysBy::Cases,
                SaysBy::Value(_) | SaysBy::Cases,
            ) => {
                let on = self.receiver(&says, above)?;
                claim.old_function(key, &was, &says, on.as_deref())?;
                claim.equals_function(&name, &says, (on.as_deref(), above))?;
            }
            (
                PartKind::Fn | PartKind::Op,
                SaysBy::Member { set, refine },
                SaysBy::Member {
                    set: set_now,
                    refine: refine_now,
                },
            ) => {
                let gives = self.new_text(says.result.unwrap_or(set_now))?;
                if self.reads_itself_through_another(key) {
                    return Err("its contract reads it through another".to_owned());
                }
                claim.stand_for(key, &says, &gives)?;
                let takes = Takes {
                    was: &was,
                    now: &says,
                    gives: Some(gives.clone()),
                    on: None,
                    is_rule: false,
                };
                let old = claim.member_of(set, refine, &gives, true)?;
                let new = claim.member_of(set_now, refine_now, &gives, false)?;
                claim.equal_truths(&takes, &old, &new)?;
            }
            (PartKind::Rule, SaysBy::Value(was_says), SaysBy::Value(now_says)) => {
                let old = claim.old_text(was_says)?;
                let new = self.new_text(now_says)?;
                let Some(above) = above else {
                    let takes = Takes {
                        was: &was,
                        now: &says,
                        gives: None,
                        on: None,
                        is_rule: true,
                    };
                    claim.equal_truths(&takes, &old, &new)?;
                    return claim.written();
                };
                let of = || "it is a rule of a node that is no function or op".to_owned();
                let (was, says) = (self.said(above), self.after.says(above));
                let (was, says) = was.zip(says).ok_or_else(of)?;
                if was.params.len() != says.params.len() {
                    return Err("what its function takes changed".to_owned());
                }
                let gives = match (says.result, says.by) {
                    (Some(result), _) | (None, SaysBy::Member { set: result, .. }) => {
                        Some(self.new_text(result)?)
                    }
                    (None, _) => None,
                };
                let on =
                    self.receiver(&says, self.after.node_part(above).and_then(|p| p.parent))?;
                let takes = Takes {
                    was: &was,
                    now: &says,
                    gives,
                    on: on.as_deref(),
                    is_rule: true,
                };
                claim.equal_truths(&takes, &old, &new)?;
            }
            _ => return Err(unread()),
        }
        claim.written()
    }

    /// The type of the `self` that `says` takes, an op of the node `above`.
    fn receiver(&self, says: &Says, above: Option<NodeKey>) -> Result<Option<String>, Unasked> {
        if says.params.iter().all(|param| param.ty.is_some()) {
            return Ok(None);
        }
        let name = above.and_then(|above| self.after.name_of(above));
        let generic = above.and_then(|above| {
            let mut uses = self.after.uses().within(above);
            let holder = self.after.uses().node(above);
            let own = uses.find(|one| one.declares && one.names == holder)?;
            let name = self.after.modelled().span(own.node);
            let next = Span::between(name.file(), name.end(), name.end().saturating_add(1));
            Some(self.new_text(next).ok()? == "[")
        });
        match (name, generic) {
            (Some(name), Some(false)) => Ok(Some(format!("`{name}`"))),
            _ => Err("it is an op of a type that takes types".to_owned()),
        }
    }

    fn new_text(&self, span: Span) -> Result<String, Unasked> {
        spelled(self.after, span, &self.now_at.named(span))
    }

    /// Whether the contract of `key`, in either design, reads `key` through
    /// another node.
    fn reads_itself_through_another(&self, key: NodeKey) -> bool {
        let of = |design: &Design| -> Vec<NodeKey> {
            let part = (design.uses().reads(key)).filter(|to| self.after.node_part(*to).is_some());
            part.collect()
        };
        let reads = of(self.before).into_iter().chain(of(self.after));
        self.after.uses().reached(reads).contains(&key)
    }
}

/// The text of `design` over `span`, with `names` spelled as they say.
fn spelled(design: &Design, span: Span, names: &Respelled) -> Result<String, Unasked> {
    let sheet = design.keyed().sheet(span.file());
    let text = sheet.and_then(|sheet| sheet.text_over(span));
    let text = text.ok_or_else(|| "its text is not at hand".to_owned())?;
    let (mut out, mut reached) = (String::new(), span.start());
    for (&start, (end, name)) in names {
        out.push_str(slice(text, span, reached, start));
        out.push_str(name);
        reached = *end;
    }
    out.push_str(slice(text, span, reached, span.end()));
    Ok(out)
}

/// `text`, which stands over `span`, from the byte `from` of its file to `to`.
fn slice(text: &str, span: Span, from: u32, to: u32) -> &str {
    let at = |byte: u32| byte.saturating_sub(span.start()) as usize;
    text.get(at(from)..at(to)).unwrap_or_default()
}

/// What stands between the parts of a node's text where some of it is left out.
const LEFT_OUT: &str = "\u{0}";

/// The pieces of `text` but the quotes around a name, with the parentheses
/// around what is left out dropped.
fn bare(text: &str) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for piece in pieces(text).filter(|piece| *piece != "`") {
        if piece == ")" && out.ends_with(&["(", LEFT_OUT]) {
            out.pop();
            out.pop();
            out.push(LEFT_OUT);
        } else {
            out.push(piece);
        }
    }
    out
}

/// `spans` with the names of the parameters and the expressions of `says`
/// left out.
fn without(spans: &[Span], says: Option<&Says>) -> Vec<Span> {
    let mut blank: Vec<Span> = Vec::new();
    if let Some(says) = says {
        blank.extend(says.params.iter().map(|param| param.at));
        match says.by {
            SaysBy::Value(value) => blank.push(value),
            SaysBy::Member { set, refine } => {
                let end = refine.map_or(set.end(), Span::end);
                blank.push(Span::between(set.file(), set.start(), end));
            }
            SaysBy::Cases | SaysBy::Nothing | SaysBy::Other => {}
        }
    }
    blank.sort_by_key(|span| span.start());
    let mut out = Vec::new();
    for span in spans {
        let mut from = span.start();
        for gap in &blank {
            if gap.file() == span.file() && gap.start() >= from && gap.end() <= span.end() {
                out.push(Span::between(span.file(), from, gap.start()));
                from = gap.end();
            }
        }
        out.push(Span::between(span.file(), from, span.end()));
    }
    out
}

/// What the two truths of a claim are read over.
struct Takes<'t> {
    was: &'t Says,
    now: &'t Says,
    /// The type of what the function gives, where they read it.
    gives: Option<String>,
    /// The type of the `self` an op is asked of.
    on: Option<&'t str>,
    /// They are what a rule says, and not a contract.
    is_rule: bool,
}

/// The name of `param` in a claim, which binds no `self`.
fn param_name(param: &SaysParam) -> String {
    match param.ty {
        Some(_) => format!("`{}`", param.name),
        None => ASKED.to_owned(),
    }
}

/// A file that states one claim beside the new design.
struct Claim<'o, 'd> {
    old: &'o Old<'d>,
    file: DesignPath,
    nth: usize,
    imports: BTreeMap<FolderPath, BTreeSet<Name>>,
    /// The function whose contract the claim is about, and the one with no
    /// contract that stands for it where the contract reads it.
    own: Option<(NodeKey, String)>,
    /// The functions and consts the change removed that the claim still
    /// reads, each with whether it is written.
    gone: BTreeSet<NodeKey>,
    owed: VecDeque<NodeKey>,
    lines: String,
    /// What the names of the old text read since the last old part stood for.
    stood: Vec<Stands>,
    old_parts: Vec<(Range<usize>, Vec<Stands>)>,
}

impl<'o, 'd> Claim<'o, 'd> {
    fn new(old: &'o Old<'d>, file: &DesignPath, nth: usize) -> Claim<'o, 'd> {
        Claim {
            old,
            file: file.clone(),
            nth,
            imports: BTreeMap::new(),
            own: None,
            gone: BTreeSet::new(),
            owed: VecDeque::new(),
            lines: String::new(),
            stood: Vec::new(),
            old_parts: Vec::new(),
        }
    }

    /// A name of the claim's own.
    fn named(&self, what: &str) -> String {
        format!("same_{what}_{}", self.nth)
    }

    /// The old text over `span`, the nodes it names brought in.
    fn old_text(&mut self, span: Span) -> Result<String, Unasked> {
        let folder = self.file.folder().clone();
        let tops = (self.old.tops)
            .range((span.file(), span.start())..(span.file(), span.end()))
            .map(|(_, key)| *key);
        for key in tops {
            let Some(at) = self.old.after.keyed().outline_of(key) else {
                continue;
            };
            let from = at.file().folder();
            let top = (self.old.after.node_part(key)).is_some_and(|part| part.parent.is_none());
            if top
                && *from != folder
                && let Some(name) = self.old.after.name_of(key)
            {
                self.imports.entry(from.clone()).or_default().insert(name);
            }
        }
        let own = self.own.as_ref();
        let stood = (self.old.was_at.declared(span).into_iter()).filter(|stands| match stands {
            Stands::Node(key) => {
                own.is_none_or(|(own, _)| own != key) && self.old.after.node_part(*key).is_some()
            }
            Stands::Std(_) | Stands::Taken(_) => true,
        });
        self.stood.extend(stood);
        let (nth, gone, owed) = (self.nth, &mut self.gone, &mut self.owed);
        let mut names = |key: NodeKey| {
            if gone.insert(key) {
                owed.push_back(key);
            }
            Ok(format!("same_gone_{}_{nth}", fair_base::Word::word(&key)))
        };
        self.old.text(span, own, &mut names)
    }

    /// The type parameters `types` as a signature writes them.
    fn types(types: &[Name]) -> String {
        if types.is_empty() {
            return String::new();
        }
        let each: Vec<String> = types.iter().map(|name| format!("`{name}`")).collect();
        format!("[{}]", each.join(", "))
    }

    fn listed(params: &[String]) -> String {
        if params.is_empty() {
            String::new()
        } else {
            format!("({})", params.join(", "))
        }
    }

    /// Writes the old `key` as a function, over the types the new one takes.
    fn old_function(
        &mut self,
        key: NodeKey,
        was: &Says,
        now: &Says,
        on: Option<&str>,
    ) -> Result<(), Unasked> {
        let mut params = Vec::new();
        for (was, now) in was.params.iter().zip(&now.params) {
            let ty = match (now.ty, on) {
                (Some(ty), _) => self.old.new_text(ty)?,
                (None, Some(on)) => on.to_owned(),
                (None, None) => return Err("it takes a `self` of no type".to_owned()),
            };
            params.push(format!("{}: {ty}", param_name(was)));
        }
        let gives = now.result.map(|ty| self.old.new_text(ty)).transpose()?;
        let named = self.named("was");
        self.function(key, was, &named, (&params, gives))
    }

    /// Writes the old `key` as a function named `named`, by its value or its
    /// case lines.
    fn function(
        &mut self,
        key: NodeKey,
        was: &Says,
        named: &str,
        (params, gives): (&[String], Option<String>),
    ) -> Result<(), Unasked> {
        let mut line = format!(
            "fn {named}{}{}",
            Self::types(&was.types),
            Self::listed(params)
        );
        if let Some(gives) = gives {
            let _ = write!(line, " → {gives}");
        }
        let from = self.lines.len() + line.len();
        self.stood.clear();
        match was.by {
            SaysBy::Value(value) => {
                let _ = write!(line, " = (\n  {}\n)", self.old_text(value)?);
            }
            SaysBy::Cases => {
                for case in self.old.before.cases_of(key) {
                    let span = case.span().ok_or("a case of it does not read")?;
                    let _ = write!(line, "\n  {}", self.old_text(span)?);
                }
            }
            SaysBy::Member { .. } | SaysBy::Nothing | SaysBy::Other => {
                return Err("it reads a node with no value that the change removed".to_owned());
            }
        }
        self.lines.push_str(&line);
        self.lines.push('\n');
        self.old_part(from);
        Ok(())
    }

    /// Notes that the lines from the byte `from` are of the old design.
    fn old_part(&mut self, from: usize) {
        let mut stood = std::mem::take(&mut self.stood);
        stood.sort();
        self.old_parts.push((from..self.lines.len(), stood));
    }

    /// Claims that the old function gives what the new one named `name` does.
    fn equals_function(
        &mut self,
        name: &Name,
        now: &Says,
        (on, above): (Option<&str>, Option<NodeKey>),
    ) -> Result<(), Unasked> {
        let mut params = Vec::new();
        for param in &now.params {
            let ty = match (param.ty, on) {
                (Some(ty), _) => self.old.new_text(ty)?,
                (None, on) => on.unwrap_or_default().to_owned(),
            };
            params.push(format!("{}: {ty}", param_name(param)));
        }
        let args: Vec<String> = now.params.iter().map(param_name).collect();
        let call = match (now.params.first(), above) {
            (Some(first), _) if first.ty.is_none() => {
                format!("{}.`{name}`({})", args[0], args[1..].join(", "))
            }
            (_, Some(above)) => {
                let above = (self.old.after.name_of(above)).ok_or("its node has no name")?;
                format!("`{above}`.`{name}`({})", args.join(", "))
            }
            (_, None) => format!("`{name}`{}", Self::listed(&args)),
        };
        let was = format!("{}{}", self.named("was"), Self::listed(&args));
        self.claims(&now.types, &params, &format!("{was} = {call}"), None);
        Ok(())
    }

    /// Writes a function of no contract that stands for `key` where its own
    /// contract reads it, since the check takes the contract of the new one to hold.
    fn stand_for(&mut self, key: NodeKey, now: &Says, gives: &str) -> Result<(), Unasked> {
        let reads = |design: &Design, points: &Points| {
            let of = design.keyed().outline_of(key);
            (of.into_iter().flat_map(OutlineAt::own_spans)).any(|span| {
                points
                    .over(*span)
                    .filter(|at| *at == Stands::Node(key))
                    .count()
                    > 1
            })
        };
        if !reads(self.old.before, &self.old.was_at) && !reads(self.old.after, &self.old.now_at) {
            return Ok(());
        }
        let mut params = Vec::new();
        for param in &now.params {
            let ty = param.ty.ok_or("the contract of an op reads the op")?;
            params.push(format!("`{}`: {}", param.name, self.old.new_text(ty)?));
        }
        let named = self.named("self");
        let (types, params) = (Self::types(&now.types), Self::listed(&params));
        let _ = writeln!(self.lines, "fn {named}{types}{params} → {gives}");
        self.own = Some((key, named));
        Ok(())
    }

    /// Claims that `says` holds for every value of `params`. Beside it stand
    /// the claim that it never holds, which shows only where the design
    /// contradicts itself, and that `alone` holds, which tells a rule that
    /// holds whatever it says.
    fn claims(&mut self, types: &[Name], params: &[String], says: &str, alone: Option<&str>) {
        let (all, shown) = (self.named("all"), self.named("shown"));
        let _ = writeln!(
            self.lines,
            "fn {all}{}{} → bool = {says}\n  rule {shown} must then result\n  rule {} must then ¬ result",
            Self::types(types),
            Self::listed(params),
            self.named("never"),
        );
        if let Some(alone) = alone {
            let _ = writeln!(
                self.lines,
                "  rule {} must then {alone}",
                self.named("alone")
            );
        }
    }

    fn either_text(&mut self, span: Span, old: bool) -> Result<String, Unasked> {
        if old {
            self.old_text(span)
        } else {
            let own = self.old.now_at.respelled(span, self.own.as_ref());
            spelled(self.old.after, span, &own)
        }
    }

    /// The truth that what the function gives, of the type `gives`, is a member
    /// of `set` that meets `refine`.
    fn member_of(
        &mut self,
        set: Span,
        refine: Option<Span>,
        gives: &str,
        old: bool,
    ) -> Result<String, Unasked> {
        let mut parts = Vec::new();
        let within = self.either_text(set, old)?;
        if bare(&within) != bare(gives) {
            parts.push(format!("({GIVEN} ∈ ({within}))"));
        } else if old {
            self.stood.clear();
        }
        if let Some(refine) = refine {
            parts.push(format!("(\n  {}\n)", self.either_text(refine, old)?));
        }
        if parts.is_empty() {
            parts.push("true".to_owned());
        }
        Ok(parts.join(" ∧ "))
    }

    /// Claims that the truths `old` and `new` are equal over what `takes` takes.
    fn equal_truths(&mut self, takes: &Takes<'_>, old: &str, new: &str) -> Result<(), Unasked> {
        let mut args = Vec::new();
        let mut each: [Vec<String>; 2] = Default::default();
        for (was, now) in takes.was.params.iter().zip(&takes.now.params) {
            let ty = match (now.ty, takes.on) {
                (Some(ty), _) => self.old.new_text(ty)?,
                (None, Some(on)) => on.to_owned(),
                // A contract reads `self` as what the op gives, and not as what it is asked of.
                (None, None) => continue,
            };
            each[0].push(format!("{}: {ty}", param_name(was)));
            each[1].push(format!("{}: {ty}", param_name(now)));
            args.push(param_name(now));
        }
        if let Some(ty) = &takes.gives {
            for params in &mut each {
                params.push(format!("{GIVEN}: {ty}"));
            }
            args.push(GIVEN.to_owned());
        }
        let (was, now) = (self.named("was"), self.named("now"));
        for (name, of, params, says) in [
            (&was, takes.was, &each[0], old),
            (&now, takes.now, &each[1], new),
        ] {
            let (types, params) = (Self::types(&of.types), Self::listed(params));
            let _ = write!(self.lines, "fn {name}{types}{params} → bool = ");
            let from = self.lines.len();
            let _ = writeln!(self.lines, "(\n  {says}\n)");
            if name == &was {
                self.old_part(from);
            }
        }
        let args = Self::listed(&args);
        let old = format!("{was}{args}");
        let alone = takes.is_rule.then_some(old.as_str());
        self.claims(
            &takes.now.types,
            &each[1],
            &format!("{old} = {now}{args}"),
            alone,
        );
        Ok(())
    }

    /// The file and its text, with each gone function it reads written too.
    fn written(mut self) -> Result<Stated, Unasked> {
        while let Some(key) = self.owed.pop_front() {
            // One it cannot write leaves its name with no declaration, which the check says.
            let _ = self.gone_function(key);
        }
        let mut text = String::from("# fair\n");
        let mut uses: BTreeSet<&str> = BTreeSet::new();
        if let Some(sheet) = self.old.after.keyed().sheet_of(&self.file) {
            uses.extend(sheet.use_texts());
        }
        for sheet in self.old.before.keyed().sheets() {
            uses.extend(
                sheet
                    .use_texts()
                    .into_iter()
                    .filter(|line| line.trim_start().starts_with("use std")),
            );
        }
        for line in uses {
            let _ = writeln!(text, "{}", line.trim());
        }
        for (folder, names) in &self.imports {
            let names: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
            let folder: Vec<String> = folder.names().iter().map(ToString::to_string).collect();
            let _ = writeln!(text, "use {} {{ {} }}", folder.join("."), names.join(", "));
        }
        let head = text.len();
        text.push_str(&self.lines);
        let stem = format!("same_claim_{}", self.nth);
        let stem = (stem.parse::<Name>()).map_err(|_| "its claim has no name".to_owned())?;
        let old = self.old_parts.into_iter();
        Ok(Stated {
            nth: self.nth,
            path: DesignPath::of(self.file.folder(), &stem),
            text,
            old: old
                .map(|(part, stood)| (head + part.start..head + part.end, stood))
                .collect(),
        })
    }

    fn gone_function(&mut self, key: NodeKey) -> Result<(), Unasked> {
        let unread = || "it reads a node the change removed".to_owned();
        let was = self.old.said(key).ok_or_else(unread)?;
        let mut params = Vec::new();
        for param in &was.params {
            let ty = param.ty.ok_or_else(unread)?;
            params.push(format!("`{}`: {}", param.name, self.old_text(ty)?));
        }
        let gives = was.result.map(|ty| self.old_text(ty)).transpose()?;
        let named = format!("same_gone_{}_{}", fair_base::Word::word(&key), self.nth);
        self.function(key, &was, &named, (&params, gives))
    }
}
