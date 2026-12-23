//! The roles the types read std's declarations by, each a word a declaration
//! of std carries as `given <word>`.

use fair_lang_base::Diagnosed;
use fair_lang_derive::Role;
use fair_names::language::{Cases, NodeKind};
use fair_names::layer::DeclaredFiles;
use fair_names::marks::{Given, NameRole, Role as _, Words};
use fair_names::standard::StdError;
use fair_names::symbols::{FieldId, Group as _, RecordId, UnitId};

use crate::kind::{Base, Chars};
use crate::num::NumBase;

/// Every role vocabulary this crate reads from std.
pub const WORDS: [Words; 4] = [
    TypeRole::WORDS,
    NodeRecordRole::WORDS,
    NodeRole::WORDS,
    TimeUnitRole::WORDS,
];

/// What the type checker reads of std: the records each type of its own is
/// written by.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
#[role(record)]
pub(crate) enum TypeRole {
    /// `bool`.
    Bool,
    /// `int`.
    Int,
    /// `ratio`.
    Ratio,
    /// `time`.
    Time,
    /// `duration`.
    Duration,
    /// `text`.
    Text,
    /// `path`.
    Path,
    /// `list[T]`.
    List,
    /// `set[T]`.
    Set,
    /// `map[K, V]`.
    Map,
    /// `TYPE`: a type as a value.
    Type,
    /// `template`: a text with holes.
    Template,
    /// `condition`: an expression its holder reads in its own scope.
    Condition,
    /// `check_code`: a check kind or one code of it.
    #[role(word = "check_code")]
    Check,
}

/// A std core record the type reader gives a meaning of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CoreTypeRole {
    /// A type role declared in `fair-types`.
    Type(TypeRole),
    /// A name-reference role declared in `fair-names`.
    Name(NameRole),
}

impl CoreTypeRole {
    /// Whether a type of the role may be written with none of the type
    /// arguments std states it takes.
    #[must_use]
    pub(crate) const fn bare(self) -> bool {
        matches!(
            self,
            Self::Type(TypeRole::Type | TypeRole::Template | TypeRole::Check)
                | Self::Name(NameRole::Name)
        )
    }
}

/// The records a value that names an op, a field or a flow reads its members
/// through.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
#[role(record)]
pub(crate) enum NodeRecordRole {
    /// What a value that names an op reads.
    #[role(word = "op_node")]
    OpRecord,
    /// What a value that names a field reads.
    #[role(word = "field_node")]
    Field,
    /// What a value that names a flow reads.
    #[role(word = "flow_node")]
    Flow,
}

/// The fields of std's node records that a value naming a node reads.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
#[role(field)]
pub enum NodeRole {
    /// The single type an op takes, or none when it takes zero or more than one.
    OpInput,
    /// The list of types an op takes, in parameter order.
    OpInputs,
    /// The type an op answers with.
    OpResult,
    /// A field's type.
    FieldType,
    /// What a flow carries.
    FlowItems,
    /// The component a flow comes from.
    FlowFrom,
    /// The component a flow goes to.
    FlowTo,
}

/// The unit a span of time counts in: a number of it, or of a unit that
/// counts in it, is a `duration`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
#[role(unit)]
pub(crate) enum TimeUnitRole {
    /// Milliseconds.
    Ms,
}

impl TypeRole {
    /// The role of the type of the checker's own `base`.
    #[must_use]
    pub(crate) const fn of_base(base: Base) -> TypeRole {
        match base {
            Base::Bool => TypeRole::Bool,
            Base::Num(NumBase::Int) => TypeRole::Int,
            Base::Num(NumBase::Ratio) => TypeRole::Ratio,
            Base::Num(NumBase::Time) => TypeRole::Time,
            Base::Num(NumBase::Duration) => TypeRole::Duration,
            Base::Chars(Chars::Text) => TypeRole::Text,
            Base::Chars(Chars::Path) => TypeRole::Path,
        }
    }
}

/// The declared std records for each reference type, so type printing reads
/// each record's declared name rather than restating `"NAME"`, `"KIND"` or
/// `"TYPE"` by hand.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub(crate) struct RefRecords {
    pub(crate) name: RecordId,
    pub(crate) kind: RecordId,
    pub(crate) ty: RecordId,
    pub(crate) member: RecordId,
    pub(crate) template: RecordId,
    pub(crate) condition: RecordId,
    pub(crate) check: RecordId,
}

/// The declarations of std the types read by role, found once when std is
/// signed and shared by every design over it.
#[derive(Clone, Debug, Diagnosed)]
pub struct TypeRoles {
    /// The records each type of the checker's own is written by.
    pub(crate) types: Given<TypeRole>,
    /// The fields of std's node records.
    pub(crate) nodes: Given<NodeRole>,
    /// The records a value that names an op, a field or a flow reads its
    /// members through.
    pub(crate) node_records: NodeRecords,
    /// The declared records for reference types.
    pub(crate) ref_records: RefRecords,
    /// The kinds of node, by `node_kind`'s variants.
    pub node_kinds: Cases<NodeKind>,
    /// The unit a span of time counts in.
    pub(crate) ms: UnitId,
}

impl TypeRoles {
    /// The member of a node std's node records read `field` as, none for
    /// any other field.
    #[must_use]
    pub fn node_role(&self, field: FieldId) -> Option<NodeRole> {
        self.nodes.role(field.symbol())
    }

    /// Finds every role the types read among the declarations of std,
    /// which `std` is the last layer of names of.
    ///
    /// # Errors
    /// std lacks a role, or has a variant with no case.
    pub(crate) fn find(std: &DeclaredFiles) -> Result<TypeRoles, StdError> {
        let types = std.given::<TypeRole>()?;
        let names = std.name_roles();
        let node_record_roles = std.given::<NodeRecordRole>()?;
        let nodes = std.given::<NodeRole>()?;
        let units = std.given::<TimeUnitRole>()?;
        let node_records = NodeRecords {
            op: node_record_roles.required(NodeRecordRole::OpRecord),
            field: node_record_roles.required(NodeRecordRole::Field),
            flow: node_record_roles.required(NodeRecordRole::Flow),
        };
        let ref_records = RefRecords {
            name: names.required(NameRole::Name),
            kind: names.required(NameRole::Kind),
            ty: types.required(TypeRole::Type),
            member: names.required(NameRole::Member),
            template: types.required(TypeRole::Template),
            condition: types.required(TypeRole::Condition),
            check: types.required(TypeRole::Check),
        };
        Ok(TypeRoles {
            types,
            nodes,
            node_records,
            ref_records,
            node_kinds: std.node_kinds().clone(),
            ms: units.required(TimeUnitRole::Ms),
        })
    }
}

/// The records a value that names an op, a field or a flow reads its
/// members through.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub(crate) struct NodeRecords {
    op: RecordId,
    field: RecordId,
    flow: RecordId,
}

impl NodeRecords {
    /// The record a value that names a node of `kind` reads its members
    /// through, where it has one.
    pub(crate) fn of(&self, kind: NodeKind) -> Option<RecordId> {
        [
            (NodeKind::Op, self.op),
            (NodeKind::Field, self.field),
            (NodeKind::Flow, self.flow),
        ]
        .into_iter()
        .find(|(of, _)| *of == kind)
        .map(|(_, record)| record)
    }
}
