//! A key read by an optional lookup and the matched payload it compares against.

use fair_names::symbols::{FieldId, MethodId, VariantId};
use fair_types::kind::TyId;

use super::{Callee, Constructed, Form, LocalRef, Operation, Pat, TermRef, Test, Written};

/// A method on one input's receiver, compared with `none` using another input as its key.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct LookupCall<'a> {
    /// The equality containing the call.
    pub claim: TermRef<'a>,
    /// The inner input, read only as the lookup argument.
    pub key: LocalRef<'a>,
    /// The receiver obtained from the outer input.
    pub receiver: TermRef<'a>,
    /// The method providing the receiver.
    pub source: MethodId,
    /// The method taking the key.
    pub operation: MethodId,
}

impl<'a> TermRef<'a> {
    /// A direct lookup in a rule over two inputs, with the key used just once.
    #[must_use]
    pub fn lookup_call(self) -> Option<LookupCall<'a>> {
        todo!()
    }

    /// The one matched record field that a method guard compares with its key parameter.
    #[must_use]
    pub fn lookup_key(self, params: &[LocalRef<'a>]) -> Option<LookupKey> {
        todo!()
    }
}

/// One record field compared with a lookup key in a pattern guard.
#[derive(Debug)]
pub struct LookupKey {
    /// The field holding the key.
    pub field: FieldId,
    /// The type of the record that holds it.
    pub record: TyId,
    member: FieldId,
    path: Vec<(FieldId, VariantId, FieldId)>,
}

impl LookupKey {
    /// Whether this unary method exposes the same record on the same match path.
    #[must_use]
    pub fn projected_by<'a>(&self, body: TermRef<'a>, params: &[LocalRef<'a>]) -> bool {
        todo!()
    }
}

/// Follow the same fields and variant payloads in the lookup and the getter.
struct Payload<'a> {
    path: Vec<(FieldId, VariantId, FieldId)>,
    local: LocalRef<'a>,
    guard: Option<TermRef<'a>>,
    value: TermRef<'a>,
}

fn field(term: TermRef<'_>) -> Option<(FieldId, TermRef<'_>)> {
    todo!()
}

/// One match on the receiver, optionally followed by one on a bound member.
fn payloads<'a>(body: TermRef<'a>, input: LocalRef<'a>) -> Vec<Payload<'a>> {
    todo!()
}

impl<'a> Payload<'a> {
    fn compared(self, key: LocalRef<'a>) -> Option<LookupKey> {
        todo!()
    }
}
