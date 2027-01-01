//! The syntax of the `.fair` language. [`Language`] reads a design file
//! into a [`File`]: its lines as a tree, and the nodes they name in a
//! [`Store`]. It writes a file back as its one text, and a [`Draft`] edits
//! a file as a tree, placing a [`MadeLine`] a tool makes as nodes. The tree's types are the language's forms,
//! expressions, types and patterns, and the outline of a file gives its
//! nodes, the lines each owns and the nodes under each. The keyword table
//! is the grammar's, and so is how a design file spells a name whose word
//! is a keyword's.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

// The derives `Build` and `Choice` name this crate's items by its name.
extern crate self as fair_syntax;

mod bound;
mod changes;
mod climb;
mod code;
mod cursor;
mod draft;
mod expression;
mod file;
mod fold;
mod forms;
mod handle;
mod kind;
mod lex;
mod made;
mod member;
mod occasion;
mod ops;
mod outline;
mod parsed;
mod pattern;
mod pieces;
mod print;
mod refusal;
mod rules;
mod says;
mod shape;
mod store;
mod surface;
mod text;
mod token;
mod tree;
mod walk;
mod word;

#[cfg(test)]
mod tests;

pub use changes::Change;
pub use climb::Spelling;
pub use code::ParseCode;
pub use draft::Lines;
pub use draft::{Draft, PutAt, TopRun};
pub use expression::{
    CollectionKind, Construct, EachBy, Expr, ExtremeBy, Extremum, HoleBound, Item, Key, MapEntry,
    Quant, QuantFold, Ranged, TheOne, ValueExpr, ValueHole,
};
pub use fold::{
    BodyFold, ComponentFold, DeclFold, DefFold, EnumChildFold, ExprFold, ExprForm, FieldPatFold,
    GoalFold, HoleBoundFold, InterfaceFold, ItemFold, MachineFold, Needs, OwnedFold, PartFold,
    PatFold, ProvidesFold, SlotFold, StepFold, TopFold, TypeChildFold, TypeFold, TypeInValue,
};
pub use handle::{Each, InStore, InlineParts, Node, ReadLines, Steps};
pub use kind::{PartKind, part_kind};
pub use refusal::{EditRefused, Error};

pub use file::{File, Language, LanguageVersion, Words};
pub use forms::{
    AliasDecl, AliasHead, AliasOf, AnswerBound, AnswerDecl, AnswerFrame, AnswerHead, Attr,
    BodyLine, BoundTo, Branch, ComponentChild, ComponentDecl, ComponentHead, ConstDecl, ConstHead,
    Decl, DoCall, EffectDecl, EffectHead, EnumChild, EnumDecl, EnumHead, FieldDecl, FlowDecl,
    FlowHead, FnDecl, ForEach, GoesTo, Grade, GradeWeight, Headed, InterfaceChild, InterfaceDecl,
    InterfaceHead, Invoke, MachineChild, MachineDecl, MachineHead, MethodBound, MethodDecl,
    MethodHead, MethodParam, NamedForm, OpDecl, OpGives, OpHead, OpInput, OpResult, Otherwise,
    Owned, PartLine, ProvidesChild, ProvidesDecl, ProvidesHead, RecordDecl, RecordHead, RecordSlot,
    RuleDecl, RuleHead, SectionDecl, SectionHead, Signature, Slots, SubsetDecl, SubsetHead, Target,
    Top, TopForm, Transition, TransitionHead, TypeChild, TypeParamDecl, TypedName, UnitDecl,
    UnitHead, UseDecl, ValueDecl, ValueHead, VarDecl, VariantDecl,
};

pub(crate) use lex::Comment;
pub use made::{MadeCall, MadeField, MadeLine, MadeOp, MadeSlot, MadeType, MadeValue, MadeVia};
pub use member::{Member, Path, SpelledPath};
pub use ops::{InfixFold, InfixOp, PrefixFold, PrefixOp};
pub use outline::{HoleWritten, Outline, OwnLine, Spot};
pub use parsed::{FileIds, Parsed, Source};
pub use pattern::{Case, FieldPat, FieldPats, NumPat, Pat, Rest, Signed};
pub use pieces::pieces;
#[cfg(feature = "fixture")]
pub use rules::parts::{Instead, PieceRead};

pub use says::{Says, SaysBy, SaysParam};
pub use store::{NodeRef, Slot, Store, Stored};
pub use surface::DeclSurface;
pub use text::{LiteralPart, TextNode, TextOf};
pub use token::{Num, NumOf, Punct};
pub use tree::{FailedHead, ForkOver, Line, ListOver, NodeId, Nodes, Origin, Over};

pub(crate) use word::Spelled;

// The grammar framework, which only this crate's forms are written in. The
// derives name these by the crate's root.
pub(crate) use climb::{Tokens, tokens};
pub(crate) use cursor::Cursor;
pub(crate) use fair_lang_derive::{Build, Choice, Walk};
pub(crate) use print::Printer;
pub(crate) use rules::{Gram, Part, Rules, Start, Starts};
// The trait `Build` and its derive share the name, in the two namespaces.
pub(crate) use shape::{Build, Entry, Lit, Shape, ShapeRead, Write, arm, rule};
pub(crate) use walk::{Visit, Walk};
pub use word::Kw;
pub(crate) use word::Word;
