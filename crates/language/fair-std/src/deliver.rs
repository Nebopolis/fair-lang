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
        matches!(self, ScopeRule::Covering)
    }

    /// The record of the `deliver` module a kind's record of the rule spreads.
    const fn record(self) -> Name {
        match self {
            ScopeRule::Grouping => fair_base::fixed!(Name, "grouping"),
            ScopeRule::Covering => fair_base::fixed!(Name, "covering"),
        }
    }

    /// The rules the rule holds of each kind of it, built as syntax lines.
    fn rule_lines(self, kind: &Name) -> Vec<MadeLine> {
        let d = fair_base::fixed!(Name, "d");
        let n = fair_base::fixed!(Name, "n");
        let covers = fair_base::fixed!(Name, "covers");
        let reach = fair_base::fixed!(Name, "reach");
        let public = fair_base::fixed!(Name, "public");
        let sees = fair_base::fixed!(Name, "sees");
        let each = || {
            let declared = fair_base::fixed!(Name, "declared");
            MadeValue::call(declared, vec![MadeValue::name(kind.clone())])
        };
        let rule_name = |prefix: &str| {
            format!("{prefix}_{kind}")
                .parse::<Name>()
                .unwrap_or_else(|_| unreachable!("rule prefix and kind name form a valid name"))
        };
        match self {
            ScopeRule::Grouping => {
                let then = MadeValue::forall(d, each(), MadeValue::truth(false));
                vec![MadeLine::must_rule(rule_name("d_whole_folders"), then)]
            }
            ScopeRule::Covering => {
                let covers_named = MadeValue::forall(
                    d.clone(),
                    each(),
                    MadeValue::name(d.clone())
                        .field(covers.clone())
                        .ne(MadeValue::empty_set()),
                );
                let public_covers = MadeValue::forall(
                    d.clone(),
                    each(),
                    MadeValue::name(d.clone())
                        .field(reach)
                        .eq(MadeValue::name(public))
                        .implies(MadeValue::forall(
                            n.clone(),
                            MadeValue::name(d.clone()).field(covers),
                            MadeValue::call(sees, vec![MadeValue::name(d), MadeValue::name(n)]),
                        )),
                );
                vec![
                    MadeLine::must_rule(rule_name("d_covers_named"), covers_named),
                    MadeLine::must_rule(rule_name("d_public_covers"), public_covers),
                ]
            }
        }
    }
}

impl DeliverModule {
    /// Builds the `deliver` module with the enum `E` written first and each
    /// kind's record written by `write`. `deliver`'s text names
    /// `deliver_reach`, which `fair-deliver` supplies through `Kinds::module`.
    #[must_use]
    pub fn build<E: OwnEnum>(write: impl FnOnce(&mut DeliverModule)) -> DeliverModule {
        let mut module = DeliverModule {
            enum_decl: E::declaration(),
            extra_enums: Vec::new(),
            kinds: Vec::new(),
            unregistered: Vec::new(),
        };
        write(&mut module);
        module
    }

    /// The record `deliver.KIND` a folder's attribute of the kind `kind`
    /// names.
    #[must_use]
    pub fn attribute(kind: &Name) -> NodePath {
        NodePath::under([MODULE], kind.clone())
    }

    /// The module's text: its own, then its enums, then each kind's record
    /// with its clarifies, its `via attr` and the rules its scope rule holds
    /// of it, in the order they were written, each printed by `fair-syntax`.
    pub(crate) fn text(self) -> String {
        let mut text = String::from(DELIVER);
        text.push_str(&self.enum_decl);
        for (_, decl) in self.extra_enums {
            text.push_str(&decl);
        }
        for kind in self.kinds {
            // A sub-folder's deliverable of the kind leaves its parent's scope, and widens nothing.
            let attr_items = vec![
                (
                    fair_base::fixed!(Name, "on"),
                    MadeValue::names(vec![fair_base::fixed!(Name, "folder")]),
                ),
                (fair_base::fixed!(Name, "reaches"), MadeValue::truth(false)),
            ];
            let record = MadeLine::deliver_record(
                kind.name.clone(),
                kind.rule.record(),
                &kind.fields,
                attr_items,
            );
            text.push_str(&record.print());
            for rule in kind.rule.rule_lines(&kind.name) {
                text.push_str(&rule.print());
            }
        }
        for kind in self.unregistered {
            let attr_items = vec![
                (
                    fair_base::fixed!(Name, "on"),
                    MadeValue::names(vec![fair_base::fixed!(Name, "folder")]),
                ),
                (fair_base::fixed!(Name, "reaches"), MadeValue::truth(false)),
            ];
            let name_ty = MadeType::named(NodePath::under([], fair_base::fixed!(Name, "NAME")));
            let set_ty = NodePath::under([], fair_base::fixed!(Name, "set"));
            let public_field = MadeField {
                name: fair_base::fixed!(Name, "public"),
                ty: MadeType::applied(set_ty, vec![name_ty]),
                default: MadeValue::empty_set(),
            };
            let record = MadeLine::unregistered_deliver_record(
                kind,
                ScopeRule::Covering.record(),
                &[public_field],
                attr_items,
            );
            text.push_str(&record.print());
        }
        text
    }

    /// Declares `kind` as an unregistered placeholder deliverable record so standalone
    /// checks validate standard `deliver` framework fields without rejecting unknown target fields.
    pub fn unregistered(&mut self, kind: &Name) {
        if !self.kinds.iter().any(|known| known.name == *kind) && !self.unregistered.contains(kind)
        {
            self.unregistered.push(kind.clone());
        }
    }

    /// Writes the record of the kind `kind` under `rule`.
    pub fn record(&mut self, kind: &Name, rule: ScopeRule, _about: &str) -> KindRecord<'_> {
        self.kinds.push(KindText {
            name: kind.clone(),
            rule,
            fields: Vec::new(),
        });
        let index = self.kinds.len() - 1;
        KindRecord {
            module: self,
            index,
        }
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
        self.module.kinds[self.index].fields.push(MadeField {
            name: field.clone(),
            ty: MadeType::named(NodePath::under([], fair_base::fixed!(Name, "bool"))),
            default: MadeValue::truth(default),
        });
        self
    }

    /// Adds the field `field`, a set of check codes that is empty where a
    /// deliverable leaves it out.
    pub fn checks(&mut self, field: &Name, _about: &str) -> &mut Self {
        let check = MadeType::named(NodePath::under([], fair_base::fixed!(Name, "CHECK")));
        let set = NodePath::under([], fair_base::fixed!(Name, "set"));
        self.module.kinds[self.index].fields.push(MadeField {
            name: field.clone(),
            ty: MadeType::applied(set, vec![check]),
            default: MadeValue::empty_set(),
        });
        self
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
        if !self
            .module
            .extra_enums
            .iter()
            .any(|(existing, _)| existing == enum_name)
            && let Some(line) = MadeLine::enumeration(
                enum_name.clone(),
                Vec::new(),
                variants.iter().map(|v| (v.clone(), Vec::new())).collect(),
            )
        {
            self.module
                .extra_enums
                .push((enum_name.clone(), line.print()));
        }
        self.module.kinds[self.index].fields.push(MadeField {
            name: field.clone(),
            ty: MadeType::named(NodePath::under([], enum_name.clone())),
            default: MadeValue::name(default.clone()),
        });
        self
    }

    /// Adds the field `field`, a set of text strings that is empty where a
    /// deliverable leaves it out.
    pub fn texts(&mut self, field: &Name, _about: &str) -> &mut Self {
        let text = MadeType::named(NodePath::under([], fair_base::fixed!(Name, "text")));
        let set = NodePath::under([], fair_base::fixed!(Name, "set"));
        self.module.kinds[self.index].fields.push(MadeField {
            name: field.clone(),
            ty: MadeType::applied(set, vec![text]),
            default: MadeValue::empty_set(),
        });
        self
    }

    /// Adds the field `field`, a text string that is empty where a deliverable
    /// leaves it out.
    pub fn text(&mut self, field: &Name, _about: &str) -> &mut Self {
        let text = MadeType::named(NodePath::under([], fair_base::fixed!(Name, "text")));
        self.module.kinds[self.index].fields.push(MadeField {
            name: field.clone(),
            ty: text,
            default: MadeValue::text(""),
        });
        self
    }

    /// Adds the field `field`, a set of design names (`set[NAME]`) that is empty
    /// where a deliverable leaves it out.
    pub fn names(&mut self, field: &Name, _about: &str) -> &mut Self {
        let name_ty = MadeType::named(NodePath::under([], fair_base::fixed!(Name, "NAME")));
        let set = NodePath::under([], fair_base::fixed!(Name, "set"));
        self.module.kinds[self.index].fields.push(MadeField {
            name: field.clone(),
            ty: MadeType::applied(set, vec![name_ty]),
            default: MadeValue::empty_set(),
        });
        self
    }
}
