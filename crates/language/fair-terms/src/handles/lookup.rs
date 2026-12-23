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
        let outer = self.peel().quantified_type()?;
        let inner = outer.body.peel().quantified_type()?;
        if outer.vars().len() != 1 || inner.vars().len() != 1 || inner.filter.is_some() {
            return None;
        }
        let row = outer.vars().next()?;
        let key = inner.vars().next()?;
        let terms = inner.body.descendants();
        if terms
            .iter()
            .filter(|t| matches!(t.form(), Form::Local(x) if x == key))
            .count()
            != 1
        {
            return None;
        }
        terms.into_iter().find_map(|claim| {
            let (left, right) = claim.equated()?;
            let call = if matches!(right.peel().form(), Form::Known(Written::None)) {
                left
            } else if matches!(left.peel().form(), Form::Known(Written::None)) {
                right
            } else {
                return None;
            };
            let Form::Call(Callee::Method(operation), _, args) = call.peel().form() else {
                return None;
            };
            let [receiver, argument] = args.as_ref() else {
                return None;
            };
            let Form::Call(Callee::Method(source), _, inputs) = receiver.form() else {
                return None;
            };
            let [input] = inputs.as_ref() else {
                return None;
            };
            (input.is_read_of(row) && matches!(argument.form(), Form::Local(x) if x == key))
                .then_some(LookupCall {
                    claim,
                    key,
                    receiver: *receiver,
                    source,
                    operation,
                })
        })
    }

    /// The one matched record field that a method guard compares with its key parameter.
    #[must_use]
    pub fn lookup_key(self, params: &[LocalRef<'a>]) -> Option<LookupKey> {
        let [base, key] = params else { return None };
        let mut choices = payloads(self, *base)
            .into_iter()
            .filter_map(|arm| arm.compared(*key));
        let choice = choices.next()?;
        choices.next().is_none().then_some(choice)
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
        let [source] = params else { return false };
        payloads(body, *source).into_iter().any(|arm| {
            arm.guard.is_none()
                && arm.path == self.path
                && field(arm.value)
                    .is_some_and(|(name, base)| name == self.member && base.is_read_of(arm.local))
        })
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
    let Form::Op(Operation::Field(member, value)) = term.form() else {
        return None;
    };
    Some((member, value))
}

/// One match on the receiver, optionally followed by one on a bound member.
fn payloads<'a>(body: TermRef<'a>, input: LocalRef<'a>) -> Vec<Payload<'a>> {
    let mut open = vec![(body, input, Vec::new())];
    let mut found = Vec::new();
    while let Some((term, source, path)) = open.pop() {
        let Form::Match(subjects, arms) = term.peel().form() else {
            continue;
        };
        let [subject] = subjects.as_ref() else {
            continue;
        };
        let Some((read, base)) = field(*subject) else {
            continue;
        };
        if !base.is_read_of(source) {
            continue;
        }
        for (i, arm) in arms.iter().enumerate() {
            let [pat] = arm.pats.as_ref() else { continue };
            let Pat::Test(Test::Arm(Constructed::Variant(tag), parts), _) = pat.form() else {
                continue;
            };
            if !arms[..i].iter().all(|earlier| earlier.disjoint(arm))
                || !parts
                    .iter()
                    .all(|(_, p)| matches!(p.form(), Pat::Bind(_) | Pat::Wild))
            {
                continue;
            }
            for (part, pat) in parts {
                let Pat::Bind(local) = pat.form() else {
                    continue;
                };
                let mut via = path.clone();
                via.push((read, tag, part));
                if arm.when.is_none() && path.is_empty() {
                    open.push((arm.value, local, via.clone()));
                }
                found.push(Payload {
                    path: via,
                    local,
                    guard: arm.when,
                    value: arm.value.peel(),
                });
            }
        }
    }
    found
}

impl<'a> Payload<'a> {
    fn compared(self, key: LocalRef<'a>) -> Option<LookupKey> {
        let (left, right) = self.guard?.equated()?;
        let member = if left.is_read_of(key) {
            right
        } else if right.is_read_of(key) {
            left
        } else {
            return None;
        };
        let (name, record) = field(member)?;
        let (part, source) = field(record)?;
        (member.ty() == key.ty() && source.is_read_of(self.local)).then_some(LookupKey {
            field: name,
            record: record.ty(),
            member: part,
            path: self.path,
        })
    }
}
