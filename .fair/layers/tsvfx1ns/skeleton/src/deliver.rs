//! The `deliver` module std is read with: its own text, `std/deliver.fair`,
//! then the enums and the kinds' records the kinds in use write through
//! [`DeliverModule`], built as real `fair-syntax` lines and rendered through
//! `fair-syntax`'s printer when std is read.
//! The record each scope rule's kinds spread and the rules it holds of each
//! of them are stated here alone.

use fair_base::{Name, NodePath};
use fair_names::language::OwnEnum;
use fair_syntax::{MadeField, MadeLine, MadeType, MadeValue};

/// The `deliver` module's own text: the records each kind's record spreads,
/// the record of a check, the given functions its rules read, and those
/// rules.
const DELIVER: &str = include_str!("../std/deliver.fair");

/// The `deliver` module's name, which every design file sees it by: std's
/// bare module.
pub(crate) const MODULE: Name = fair_base::fixed!(Name, "deliver");

/// The `deliver` module as the kinds in use write it: its enum, then one
/// record per kind, each an attribute of a folder that spreads its scope
/// rule's record and adds the kind's own fields. [`crate::Std::read`] takes
/// it and reads its text as std's bare module.
#[derive(Debug)]
pub struct DeliverModule {
    /// The enum declaration written into `deliver`.
    enum_decl: String,
    /// Additional enums declared by kind fields, deduplicated by enum name.
    extra_enums: Vec<(Name, String)>,
    kinds: Vec<KindText>,
    /// Unregistered deliverable kinds allowed in standalone checking mode.
    unregistered: Vec<Name>,
}

/// One kind's record as its writer states it.
#[derive(Debug)]
struct KindText {
    name: Name,
    rule: ScopeRule,
    fields: Vec<MadeField>,
}

/// The scope rule a kind's record is written under, which names the record
/// it spreads and the rules it holds of each kind of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScopeRule {
    /// Whole folders that hold the deliverables of the kind it groups, as a
    /// workspace: `deliver.grouping`.
    Grouping,
    /// Parts of the design, its folder's or those it names, as a code package
    /// or page: `deliver.covering`.
    Covering,
}

impl ScopeRule {
    /// Whether a deliverable of a kind of the rule may be a named value that
    /// names what it covers.
    #[must_use]
    pub const fn named(self) -> bool {
        todo!()
    }

    /// The record of the `deliver` module a kind's record of the rule spreads.
    const fn record(self) -> Name {
        todo!()
    }

    /// The rules the rule holds of each kind of it, built as syntax lines.
    fn rule_lines(self, kind: &Name) -> Vec<MadeLine> {
        todo!()
    }
}

impl DeliverModule {
    /// Builds the `deliver` module with the enum `E` written first and each
    /// kind's record written by `write`. `deliver`'s text names
    /// `deliver_reach`, which `fair-deliver` supplies through `Kinds::module`.
    #[must_use]
    pub fn build<E: OwnEnum>(write: impl FnOnce(&mut DeliverModule)) -> DeliverModule {
        todo!()
    }

    /// The record `deliver.KIND` a folder's attribute of the kind `kind`
    /// names.
    #[must_use]
    pub fn attribute(kind: &Name) -> NodePath {
        todo!()
    }

    /// The module's text: its own, then its enums, then each kind's record
    /// with its clarifies, its `via attr` and the rules its scope rule holds
    /// of it, in the order they were written, each printed by `fair-syntax`.
    pub(crate) fn text(self) -> String {
        todo!()
    }

    /// Declares `kind` as an unregistered placeholder deliverable record so standalone
    /// checks validate standard `deliver` framework fields without rejecting unknown target fields.
    pub fn unregistered(&mut self, kind: &Name) {
        todo!()
    }

    /// Writes the record of the kind `kind` under `rule`.
    pub fn record(&mut self, kind: &Name, rule: ScopeRule, _about: &str) -> KindRecord<'_> {
        todo!()
    }
}

/// A kind's record being written, to which the kind adds its own fields.
#[derive(Debug)]
pub struct KindRecord<'m> {
    module: &'m mut DeliverModule,
    index: usize,
}

impl KindRecord<'_> {
    /// Adds the field `field`, a truth that is `default` where a deliverable
    /// leaves it out.
    pub fn truth(&mut self, field: &Name, default: bool, _about: &str) -> &mut Self {
        todo!()
    }

    /// Adds the field `field`, a set of check codes that is empty where a
    /// deliverable leaves it out.
    pub fn checks(&mut self, field: &Name, _about: &str) -> &mut Self {
        todo!()
    }

    /// Adds an enumerated choice field `field` whose type is `enum_name` with
    /// `variants` and default `default`, registering the enum in `deliver` once.
    pub fn choice(
        &mut self,
        field: &Name,
        enum_name: &Name,
        variants: &[Name],
        default: &Name,
        _about: &str,
    ) -> &mut Self {
        todo!()
    }

    /// Adds the field `field`, a set of text strings that is empty where a
    /// deliverable leaves it out.
    pub fn texts(&mut self, field: &Name, _about: &str) -> &mut Self {
        todo!()
    }

    /// Adds the field `field`, a text string that is empty where a deliverable
    /// leaves it out.
    pub fn text(&mut self, field: &Name, _about: &str) -> &mut Self {
        todo!()
    }

    /// Adds the field `field`, a set of design names (`set[NAME]`) that is empty
    /// where a deliverable leaves it out.
    pub fn names(&mut self, field: &Name, _about: &str) -> &mut Self {
        todo!()
    }
}
