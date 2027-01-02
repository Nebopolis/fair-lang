//! Members and paths. A member is a name read of a holder: a field of a
//! record, a variant of an enum, a node of a folder. It is looked up in
//! its holder and never in a scope, so it is a node of its own type, and
//! where the grammar asks one it takes any word, a keyword's too.

use std::fmt;

use fair_base::{Is, Name};
use fair_lang_base::{Diagnosed, Fixed, Id, Reported, Table};
use strum::VariantArray as _;

use crate::climb::OneOf;
use crate::cursor::Cursor;
use crate::expression::mark;
use crate::print::Printer;
use crate::rules::{Gram, Rules, Start, Starts};
use crate::shape::{Compose, Hole, Ident, NameLex, Shape, ShapeRead, Terminal, Write};
use crate::store::{Slot, Store};
use crate::token::{OpenClass, Punct, TokClass};
use crate::tree::{Grows, Origin};
use crate::{Build, Choice, Kw, Spelled, Walk, rule};

/// The keywords a member is written as with no quote marks: every one but
/// `etc`, which ends a list of members, and `pub`, which marks a field's visibility.
static WORDS: [Kw; Kw::VARIANTS.len() - 2] = {
    let mut words = [Kw::Use; Kw::VARIANTS.len() - 2];
    let (mut from, mut to) = (0, 0);
    while from < Kw::VARIANTS.len() {
        let kw = Kw::VARIANTS[from] as usize;
        if kw != Kw::Etc as usize && kw != Kw::Pub as usize {
            words[to] = Kw::VARIANTS[from];
            to += 1;
        }
        from += 1;
    }
    words
};

/// A keyword read as the name that is its word, and written bare.
#[derive(Clone, Copy, Debug)]
struct Worded;

impl Worded {
    const fn words() -> OneOf<Kw> {
        OneOf::among(&WORDS)
    }

    /// Whether `name` is written bare as a member though it is a keyword's word.
    fn takes(name: &Name) -> bool {
        Kw::of(name).is_some_and(|word| WORDS.contains(&word))
    }
}

impl Shape for Worded {
    type Out = Name;

    fn start<R: Starts>(&self, rules: &mut R) -> Start {
        Worded::words().start(rules)
    }

    fn gram(&self, rules: &mut Rules) -> Gram {
        Worded::words().gram(rules)
    }
}

impl<S> ShapeRead<S> for Worded {
    fn read(&self, cur: &mut Cursor<'_, S>) -> Result<Name, Reported> {
        let word = Worded::words().read(cur)?;
        // Every keyword's word is a name; the word table's test reads each.
        word.into_str()
            .parse::<Name>()
            .ok()
            .ok_or_else(|| cur.stop("a keyword's word is a name"))
    }
}

impl<S> Write<S> for Worded {
    fn write(&self, name: &Name, out: &mut Printer<'_, S>) {
        // It stands as a name does against the tokens beside it.
        out.put(TokClass::open(OpenClass::NAME), name.as_str());
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Choice, Walk, Is, fair_base::Visit)]
#[choice(store = Store, shape = MemberWordShape, on = MemberWord)]
#[is(on = MemberWord)]
#[visit(reading = MemberWordReading, all = MemberWordWalk, each = OnMemberWord, vis = "pub(crate)")]
pub(crate) enum Wording {
    #[arm(Terminal(NameLex).is::<PlainMember>())]
    Name(PlainMember),
    #[arm(keyword().is::<WordMember>())]
    Word(WordMember),
}

/// How a member's name is written: as a name, or as a keyword's word.
#[derive(Clone, Debug, Walk)]
pub(crate) struct MemberWord(pub(crate) Wording);

/// A member written as a name.
#[derive(Clone, PartialEq, Eq, Debug, Build, Walk)]
#[build(store = Store)]
pub(crate) struct PlainMember(pub(crate) Name);

/// A member written bare as a keyword's word.
#[derive(Clone, PartialEq, Eq, Debug, Build, Walk)]
#[build(store = Store)]
pub(crate) struct WordMember(pub(crate) Name);

rule! {
    /// A keyword where it is a member's word: any but `etc`.
    pub(crate) WordRule in Store = "KEYWORD": Name => Worded
}

pub(crate) fn keyword() -> Hole<WordRule> {
    Hole::new()
}

impl MemberWord {
    /// How the member `name` is written.
    pub(crate) fn of(name: &Name) -> MemberWord {
        MemberWord(if Worded::takes(name) {
            Wording::Word(WordMember(name.clone()))
        } else {
            Wording::Name(PlainMember(name.clone()))
        })
    }
}

/// A name read of a holder. It is a node of its own, apart from the names
/// a scope resolves.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub struct Member(Name);

impl Table for Member {
    type Ids = Fixed;
}

impl Member {
    /// The member named `name`.
    #[must_use]
    pub(crate) const fn new(name: Name) -> Member {
        Member(name)
    }

    /// The member's name.
    #[must_use]
    pub(crate) const fn name(&self) -> &Name {
        &self.0
    }
}

impl Build<Store, MemberWord> for Member {
    fn build(word: MemberWord, _: Origin, _: &mut Store) -> Member {
        match word.0 {
            Wording::Name(PlainMember(name)) | Wording::Word(WordMember(name)) => Member(name),
        }
    }

    fn pieces(&self, _: &Store) -> MemberWord {
        MemberWord::of(&self.0)
    }
}

/// A name and the members read of it in turn: `jobs.runners.node`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct Path {
    /// The name a scope resolves.
    pub(crate) head: Id<Name>,
    /// Each member read of what is before it.
    pub(crate) rest: Vec<Id<Member>>,
}

// Written by hand, since its walk hands the path itself to a visit.
impl Build<Store, (Id<Name>, Vec<Id<Member>>)> for Path {
    fn build((head, rest): (Id<Name>, Vec<Id<Member>>), _: Origin, _: &mut Store) -> Path {
        Path { head, rest }
    }

    fn pieces(&self, _: &Store) -> (Id<Name>, Vec<Id<Member>>) {
        (self.head, self.rest.clone())
    }
}

impl Path {
    /// The node of its last name, which says what the whole path names.
    #[must_use]
    pub fn last(&self) -> Slot {
        let last = self.rest.last();
        last.map_or(Slot::from(self.head), |last| Slot::from(*last))
    }

    /// The node of each of its names, the head first.
    pub(crate) fn slots(&self) -> impl Iterator<Item = Slot> + '_ {
        let rest = self.rest.iter().map(|member| Slot::from(*member));
        std::iter::once(Slot::from(self.head)).chain(rest)
    }

    /// The path of `head` and then each of `rest`, its nodes made without
    /// text in `store`.
    pub(crate) fn made(head: &Name, rest: &[Name], store: &mut Store) -> Path {
        let head = Grows::<Name>::nodes_mut(store).alloc(head.clone(), Origin::Made);
        let rest = (rest.iter())
            .map(|word| {
                Grows::<Member>::nodes_mut(store).alloc(Member::new(word.clone()), Origin::Made)
            })
            .collect();
        Path { head, rest }
    }

    /// Each of its names in `store`, the head first: the one read of a
    /// path's names.
    pub(crate) fn names<'s>(&'s self, store: &'s Store) -> impl Iterator<Item = &'s Name> + 's {
        let rest = self.rest.iter().map(|id| store.get(*id).name());
        std::iter::once(store.get(self.head)).chain(rest)
    }
}

/// Names read in turn, as a design file writes a path of them: the first
/// as a name is spelled, and each after it as a member, bare unless it is
/// `etc`.
#[derive(Clone, Copy, Debug)]
pub struct SpelledPath<'n>(pub &'n [Name]);

impl fmt::Display for SpelledPath<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some((head, rest)) = self.0.split_first() else {
            return Ok(());
        };
        Spelled(head).fmt(f)?;
        rest.iter()
            .try_for_each(|member| write!(f, ".{}", MemberWord::of(member)))
    }
}

impl fmt::Display for MemberWord {
    /// A keyword's word bare, any other name as a design file spells it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Wording::Word(WordMember(name)) => f.write_str(name.as_str()),
            Wording::Name(PlainMember(name)) => Spelled(name).fmt(f),
        }
    }
}

pub(crate) fn member() -> Hole<MemberRule> {
    Hole::new()
}

pub(crate) fn path() -> Hole<PathRule> {
    Hole::new()
}

rule! {
    /// A member: any word but `etc`, a keyword or not.
    pub(crate) MemberRule in Store = "MEMBER": Id<Member> => MemberWordShape.is::<Member>().kept()
}

rule! {
    /// A name with the members read of it.
    pub(crate) PathRule in Store = "QNAME": Path => Ident
        .then(mark(Punct::Period).before(member()).rep())
        .is::<Path>()
}
