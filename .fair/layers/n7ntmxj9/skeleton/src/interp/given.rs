//! What the design gives beside its terms, read as known values: the
//! attributes in effect, std's functions over the design's own nodes, the
//! members of a node a value names, and the values declared of a record.

use std::collections::BTreeSet;
use std::rc::Rc;

use fair_syntax::NodeRef;

use fair_names::layout::LaidOut;
use fair_names::symbols::{
    ComponentId, ConstId, FieldId, FnId, Group as _, Holder, InterfaceId, MachineId, OfHolder,
    OpId, RecordId, RuleId, Sym, ValueId,
};
use fair_sema::form::{AttrSite, Valued};
use fair_sema::model::value::{ModelPartial, ModelValue};
use fair_sema::model::view::ViewLayout;
use fair_sema::std_items::WireRoles;
use fair_sema::std_items::role::{CoreNative, ModelFn};
use fair_terms::{Form, Operation, TermRef};
use fair_types::fit::Coercion;
use fair_types::kind::TyId;
use fair_types::role::NodeRole;
use fair_value::{Interim, MemberPath, NoValue, Value};

use super::forms::known_of;
use super::handles::Why;
use super::session::{DeclaredOf, Interpreting, Meaning, Meant, Standing};
use super::theory::World;

/// The set of the nodes `each`.
fn nodes(each: impl IntoIterator<Item = Sym>) -> Value {
    todo!()
}

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// The attribute of the type `record` that the attributes `chain`
    /// make, the nearest first: each field from the nearest that gives it,
    /// or else its default.
    pub(super) fn attribute(
        &mut self,
        chain: &[AttrSite],
        record: RecordId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The attribute of the type `record` that `node` carries in effect,
    /// each field from the nearest attribute that gives it or else its
    /// default, and none where it carries none, which is read as `absent`.
    fn attr_of(
        &mut self,
        node: Holder,
        record: RecordId,
        absent: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The wire's spelling of the member `named` is, a value of an enum
    /// spelled as its variant is; none where it is no member.
    fn name_of_value(
        &mut self,
        named: &Value,
        (ty, at): (TyId, NodeRef),
        w: &mut W,
    ) -> Option<Result<Value, Why>> {
        todo!()
    }

    /// The text of the member `member` as the wire spells it: its
    /// `wire_name`, else as the `wire` case its holder carries spells it,
    /// by the native `spell_wire` called at `at`, else as the design writes
    /// it.
    fn name_of(&mut self, member: Sym, (ty, at): (TyId, NodeRef), w: &mut W) -> Result<Value, Why> {
        todo!()
    }

    /// The text of the shown `member` of `element` in a view's line: the
    /// value its path reads of the element, `none` where the path passes
    /// through `none`, or a function's at the element, spelled as the
    /// view's layout spells it; none where it has none.
    fn view_cell(
        &mut self,
        member: &MemberPath,
        element: &fair_value::EvalValue,
        (ty, at): (TyId, NodeRef),
        w: &mut W,
    ) -> Result<Option<String>, Why> {
        todo!()
    }

    /// `name_of(v)` for a symbolic value of an enum type (including one
    /// coerced to `NAME` via `Coercion::Variant`): chooses each variant's wire
    /// spelling by `is_variant`.
    pub(super) fn name_of_symbolic(
        &mut self,
        arg_term: TermRef<'m>,
        subject: &Meant<'m, W>,
        (ty, at): (TyId, NodeRef),
        w: &mut W,
    ) -> Result<Option<Meant<'m, W>>, Why> {
        todo!()
    }

    /// The value of std's model function `of`, read as `model` says, at
    /// the known `args`: one match over `ModelFn`.
    pub(super) fn model_call(
        &mut self,
        of: FnId,
        model: ModelFn,
        args: &[Interim],
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The lines the layout of `view` writes of the list `elements`; none
    /// where it states no layout or a cell has no text.
    fn view_lines(
        &mut self,
        view: &Value,
        elements: &Value,
        (ty, at): (TyId, NodeRef),
        w: &mut W,
    ) -> Result<Option<Box<[Value]>>, Why> {
        todo!()
    }

    /// Members of an interface (`is_interface`) or record (`!is_interface`).
    fn laid_out_members(
        &self,
        arg: Option<&Value>,
        is_interface: bool,
        of: FnId,
    ) -> Result<Value, Why> {
        todo!()
    }

    /// Components of the design carrying `std.world.part_of { of = target }`.
    fn refined_by(&mut self, target: Holder, w: &mut W) -> Value {
        todo!()
    }

    /// The member `field` of the node `node` names: an op's
    /// input and result types, a field's type, a flow's items and ends.
    pub(super) fn node_member(&mut self, node: Holder, field: FieldId) -> Meaning<'m, W> {
        todo!()
    }

    /// Each value declared of the record `record`, by a value line or a
    /// const, in the order declared, with its value or why it has none,
    /// asked once per record.
    pub(super) fn declared_of(&mut self, record: RecordId, w: &mut W) -> Rc<[DeclaredOf]> {
        todo!()
    }
}
