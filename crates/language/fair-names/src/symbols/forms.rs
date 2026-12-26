//! How a name is read where a type or a value is asked, each a public
//! enum: a stage that translates the form matches it.

use fair_base::Name;
use fair_lang_base::{Diagnosed, Leaf};

use super::{
    AliasId, BoundName, ConstId, EachId, EffectId, EnumId, FieldId, FnId, Group, InterfaceId,
    MachineId, MethodId, OpId, ParamId, RecordId, SubsetId, SymbolKind, TypeParamId, UnitId,
    ValueId, VarId, VariantId,
};

/// What a step changes and a term reads.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Group)]
pub enum StatePlace {
    /// A var.
    Var(VarId),
    /// The one instance of a machine whose state is no var's field.
    Instance(MachineId),
    /// What a file, a dir or a log of the store, declared by a value
    /// line, holds.
    Store(ValueId),
}

/// A form's own local, which no line of the design declares. Its name is
/// the name the form binds it by.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub enum FormLocal {
    /// `self`: the value a `where` is asked of.
    SelfValue,
    /// `result`: what a function gives, in its rule.
    Result,
    /// The `nth` parameter an op takes (`0` is `input` when unnamed).
    Input(usize),
    /// `answer`: what an op answers with, in a rule over it or in a
    /// provider's definition of it.
    Answer,
    /// `this`: the value that answers an op, in a rule over it or in a
    /// provider's definition of it.
    This,
    /// The instance a machine runs over, where no var of the design is
    /// it: its fields are read by their names alone.
    Instance,
}

impl FormLocal {
    /// The words of the language a design writes. A machine's instance is
    /// written by no word.
    const WORDS: [FormLocal; 5] = [
        FormLocal::SelfValue,
        FormLocal::Result,
        FormLocal::Input(0),
        FormLocal::Answer,
        FormLocal::This,
    ];

    /// The word `name` spells, which alone names nothing a design declares.
    #[must_use]
    pub fn reserved(name: &Name) -> Option<FormLocal> {
        let spells = |word: &FormLocal| name.as_str() == <&str>::from(*word);
        FormLocal::WORDS.into_iter().find(spells)
    }

    /// The word that keeps `name` from a declaration of `kind`: none for
    /// one a design names after what holds it.
    #[must_use]
    pub(crate) fn keeps(name: &Name, kind: SymbolKind) -> Option<FormLocal> {
        let bare = match kind {
            SymbolKind::Module
            | SymbolKind::Section
            | SymbolKind::Variant
            | SymbolKind::Subset
            | SymbolKind::Field
            | SymbolKind::Op
            | SymbolKind::Method
            | SymbolKind::Provision
            | SymbolKind::Answer
            | SymbolKind::FormName => false,
            SymbolKind::Record
            | SymbolKind::Enum
            | SymbolKind::Alias
            | SymbolKind::Unit
            | SymbolKind::Const
            | SymbolKind::Var
            | SymbolKind::Fn
            | SymbolKind::Effect
            | SymbolKind::Machine
            | SymbolKind::Rule
            | SymbolKind::Interface
            | SymbolKind::Component
            | SymbolKind::Value
            | SymbolKind::TypeParam
            | SymbolKind::Param
            | SymbolKind::Each
            | SymbolKind::Ranged
            | SymbolKind::Bind => true,
        };
        FormLocal::reserved(name).filter(|_| bare)
    }

    /// What its name stands for, as a finding words it.
    #[must_use]
    pub const fn stands_for(self) -> &'static str {
        match self {
            FormLocal::SelfValue => "the value asked",
            FormLocal::Result => "the value given",
            FormLocal::Input(_) => "the op's input",
            FormLocal::Answer => "the op's answer",
            FormLocal::This => "the value that answers the op",
            FormLocal::Instance => "the instance the machine runs over",
        }
    }
}

impl From<FormLocal> for &'static str {
    fn from(local: FormLocal) -> &'static str {
        match local {
            FormLocal::SelfValue => "self",
            FormLocal::Result => "result",
            FormLocal::Input(_) => "input",
            FormLocal::Answer => "answer",
            FormLocal::This => "this",
            FormLocal::Instance => "instance",
        }
    }
}

/// What a name with no argument calls: a function, an effect, or an op
/// asked with no input.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Group)]
pub enum ValueCall {
    /// A function.
    Fn(FnId),
    /// An effect.
    Effect(EffectId),
    /// An op.
    Op(OpId),
    /// An inherent op on a record, enum, or type.
    Method(MethodId),
}

/// How a name that names a type is read as one, with the id of what it
/// names as its kind's own.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Group)]
pub enum TypeForm {
    /// A record, with its type arguments.
    Record(RecordId),
    /// An enum, with its type arguments.
    Enum(EnumId),
    /// The variants of a subset, of its enum.
    Subset(SubsetId),
    /// What an alias stands for, at its arguments.
    Alias(AliasId),
    /// A unit's quantity.
    Unit(UnitId),
    /// A type parameter.
    Param(TypeParamId),
    /// An interface, with its type arguments.
    Interface(InterfaceId),
}

impl TypeForm {
    /// The record, none for another form.
    #[must_use]
    pub(crate) const fn as_record(self) -> Option<RecordId> {
        match self {
            TypeForm::Record(of) => Some(of),
            TypeForm::Enum(_)
            | TypeForm::Subset(_)
            | TypeForm::Alias(_)
            | TypeForm::Unit(_)
            | TypeForm::Param(_)
            | TypeForm::Interface(_) => None,
        }
    }
}

/// A declaration read as a value by the type it states: a const, a var or
/// a declared value.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Group)]
pub enum StatedId {
    /// A const.
    Const(ConstId),
    /// A var.
    Var(VarId),
    /// A declared value of a record.
    Value(ValueId),
}

/// How a name is read where a value is asked, with the id of what it
/// names as its kind's own. A symbol of no form is no value: the name of
/// its node, where one is asked.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Group)]
pub enum ValueForm {
    /// A parameter of the declaration read.
    Param(ParamId),
    /// A const, a var or a declared value, by the type it states.
    Stated(StatedId),
    /// A function or an effect, called where it takes no argument, or an
    /// op, asked with no input.
    Called(ValueCall),
    /// A variant, of no field.
    Variant(VariantId),
    /// A field of the instance read.
    Field(FieldId),
    /// The member a machine runs an instance for.
    Each(EachId),
    /// A name bound in another expression.
    Bound(BoundName),
}
