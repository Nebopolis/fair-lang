//! The declarations of std the checker knows by what they are for. Each
//! carries `given <word>` in std's text, and a closed list of roles finds
//! the declarations that carry its words once, when std is declared. One
//! that is missing stops the load.

use std::collections::BTreeMap;

use fair_lang_base::{Diagnosed, Diags, Leaf};
use fair_lang_derive::OwnEnum;
use fair_names::language::{Cases, Discharge, LibraryEnum, NodeKind, OwnEnum as _};
use fair_names::layer::DeclaredFiles;
use fair_names::marks::{Given, NameRole, Role, Words};
use fair_names::standard::StdError;
use fair_names::symbols::{EffectId, FieldId, FnId, Group as _, RecordId, VarId};
use fair_terms::Op;

use crate::form::AttrParts;
use crate::model::view::LineLayout;
use crate::term::{Viewed, Viewing};

pub mod role;

use fair_types::role::WORDS as TYPE_ROLE_WORDS;
use role::{CoreNative, HistoryFn, InterpRole, ModelFn, ModelRole};

/// What std's natives claim of std's functions, typed by their role vocabulary
/// `R`.
#[derive(Clone, Copy)]
pub struct Claims<R: Role> {
    reads_design: fn(R) -> bool,
}

impl<R: Role> Claims<R> {
    /// Claims for natives whose role vocabulary is `R`, with `reads_design`
    /// saying which roles read the design being evaluated.
    #[must_use]
    pub const fn of(reads_design: fn(R) -> bool) -> Claims<R> {
        Claims { reads_design }
    }

    /// Whether `role` reads the design being evaluated.
    pub(crate) fn reads_design(self, role: R) -> bool {
        (self.reads_design)(role)
    }
}

/// Whether a log of the store lives in memory or on disk (`std.store.keeping`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf, OwnEnum)]
pub enum Keeping {
    /// Lives in the lifespan of what declares it.
    Memory,
    /// Outlives the lifespan.
    Disk,
}

impl LibraryEnum for Keeping {}

/// What a flow promises of arrivals (`std.core.delivery_mode`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf, OwnEnum)]
pub enum DeliveryMode {
    /// Each item arrives once and in the order sent.
    Ordered,
    /// Only the newest item is sure to arrive; an older one may be lost.
    Newest,
}

impl LibraryEnum for DeliveryMode {}

/// The words of the core's vocabularies, for the load's mark check: the
/// names, the built-in enums, the types, the nodes' records, fields and
/// time unit, the computed functions, the functions that read the design and
/// its history, the model, the interpretation, and the functions std's natives
/// compute.
pub const CORE_WORDS: &[Words] = &[
    NameRole::WORDS,
    NodeKind::WORDS,
    Discharge::WORDS,
    TYPE_ROLE_WORDS[0],
    TYPE_ROLE_WORDS[1],
    TYPE_ROLE_WORDS[2],
    TYPE_ROLE_WORDS[3],
    Op::WORDS,
    ModelFn::WORDS,
    HistoryFn::WORDS,
    ModelRole::WORDS,
    InterpRole::WORDS,
    CoreNative::WORDS,
    LineLayout::WORDS,
    Keeping::WORDS,
    DeliveryMode::WORDS,
];

/// An attribute type's mark and the fields of its record.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub(crate) struct AttrRoles {
    pub(crate) record: RecordId,
    pub(crate) on: FieldId,
    pub(crate) repeatable: FieldId,
    pub(crate) conflicts: FieldId,
    pub(crate) reaches: FieldId,
}

/// The mark of an effect whose call steps a machine, with its fields.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub(crate) struct StepOfRoles {
    pub(crate) record: RecordId,
    pub(crate) machine: FieldId,
    pub(crate) on: FieldId,
}

/// The mark of an attribute type whose carriers live one lifespan, with its fields.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub(crate) struct LifespanRoles {
    pub(crate) record: RecordId,
    pub(crate) ends: FieldId,
    pub(crate) cuts: FieldId,
}

/// The mark of a flow that promises how items arrive, with its field and enum cases.
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct DeliversRoles {
    pub(crate) record: RecordId,
    pub(crate) as_field: FieldId,
    pub(crate) cases: Cases<DeliveryMode>,
}

/// The records a wire spells a member's name by.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub struct WireRoles {
    /// The spelling a format writes the members of a record or enum in.
    pub wire: RecordId,
    /// The case a wire spells names in.
    pub case: FieldId,
    /// The one spelling an outside format writes a member in.
    pub name: RecordId,
    /// That spelling.
    pub text: FieldId,
}

/// The marks of std.cli and std.http that say how a command and a route are
/// written, each with the fields the surface check reads.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub(crate) struct SurfaceRoles {
    pub(crate) program: Option<RecordId>,
    pub(crate) program_options: Option<FieldId>,
    pub(crate) word: Option<RecordId>,
    pub(crate) word_name: Option<FieldId>,
    pub(crate) positional: Option<RecordId>,
    pub(crate) group: Option<RecordId>,
    pub(crate) group_prefixed: Option<FieldId>,
    pub(crate) env: Option<RecordId>,
    pub(crate) env_name: Option<FieldId>,
    pub(crate) service: Option<RecordId>,
    pub(crate) headers: Option<RecordId>,
    pub(crate) headers_from: Option<FieldId>,
    pub(crate) route: Option<RecordId>,
    pub(crate) route_path: Option<FieldId>,
    pub(crate) route_method: Option<FieldId>,
    pub(crate) bodiless: Option<RecordId>,
    pub(crate) query: Option<RecordId>,
    pub(crate) header: Option<RecordId>,
    pub(crate) header_name: Option<FieldId>,
    pub(crate) body: Option<RecordId>,
    pub(crate) status: Option<RecordId>,
    pub(crate) status_code: Option<FieldId>,
}

/// The record of a view, the fields that state its layout, and the mark
/// that gives a variant the word its lines spell it as.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub(crate) struct ViewRoles {
    pub(crate) record: RecordId,
    pub(crate) of: FieldId,
    pub(crate) at: FieldId,
    pub(crate) shows: FieldId,
    pub(crate) layout: FieldId,
    pub(crate) word: Option<(RecordId, FieldId)>,
}

/// The declarations of std the checker reads by their roles, found once
/// when std is declared and shared by every design over it. Each role is
/// answered in one place.
#[derive(Clone, Debug, Diagnosed)]
pub struct Vocab {
    /// The moment of the step being taken, which every reader of a step's
    /// places has.
    pub(crate) now: VarId,
    /// The effect that sends a value along the flows from its component.
    pub(crate) send: EffectId,
    /// The function that gives the one member of a set.
    pub(crate) the_one: FnId,
    /// The mark of a record that is an attribute type, with its fields.
    pub(crate) attr: AttrRoles,
    /// The mark of an effect whose call steps a machine, with its fields.
    pub(crate) step_of: StepOfRoles,
    /// The mark of an attribute type whose carriers live one lifespan, with its fields.
    pub(crate) lifespan: LifespanRoles,
    /// The mark of a machine that says where a run of it may rest.
    pub(crate) rests: RecordId,
    /// The states it names.
    pub(crate) rests_at: FieldId,
    /// The mark of a flow that promises how items arrive.
    pub(crate) delivers: DeliversRoles,
    /// The records a wire spells a member's name by.
    pub(crate) wire: WireRoles,
    /// The mark of a function whose body holds for every value of its
    /// parameters.
    pub(crate) law: RecordId,
    /// The mark of a rule or a law checked at each value up to a size.
    pub(crate) upto: RecordId,
    /// That size.
    pub(crate) upto_size: FieldId,
    /// The mark of what names the rules that show it.
    pub(crate) holds_by: RecordId,
    /// Those rules.
    pub(crate) holds_by_rules: FieldId,
    /// The mark of what states one answer that meets its contract.
    pub(crate) met_by: RecordId,
    /// That answer.
    pub(crate) met_by_answer: FieldId,
    /// The optional `std.core.held` record mark.
    pub(crate) held: Option<RecordId>,
    /// The optional `std.core.reads_held` function mark.
    pub(crate) reads_held: Option<RecordId>,
    /// The optional `std.core.rule_advice` rule mark.
    pub(crate) rule_advice: Option<RecordId>,
    /// The optional `say` field of `std.core.rule_advice`.
    pub(crate) rule_advice_say: Option<FieldId>,
    /// The optional mark of a fact the world decides.
    pub(crate) observed: Option<RecordId>,
    /// The optional channel field of `observed`.
    pub(crate) observed_by: Option<FieldId>,
    /// The optional source field of `observed`.
    pub(crate) observed_of: Option<FieldId>,
    /// The optional mark of a component that is the outside.
    pub(crate) outside: Option<RecordId>,
    /// The optional version field of `outside`.
    pub(crate) outside_version: Option<FieldId>,
    /// The optional mark of a world fact (`std.observed.fact`).
    pub(crate) fact: Option<RecordId>,
    /// The optional mark of a component refining a higher-level component (`std.world.part_of`).
    pub(crate) component_refines: Option<RecordId>,
    /// The optional target component field of `std.world.part_of`.
    pub(crate) refines_of: Option<FieldId>,
    /// The optional mark of an event its own component's timer raises.
    pub(crate) timer: Option<RecordId>,
    /// The optional wait field of `timer`.
    pub(crate) timer_after: Option<FieldId>,
    /// The optional mark of a call that is given up after a time.
    pub(crate) limit: Option<RecordId>,
    /// The optional wait field of `limit`.
    pub(crate) limit_most: Option<FieldId>,
    /// The optional mark of a call whose program is not waited for.
    pub(crate) detached: Option<RecordId>,
    /// The optional mark of an effect whose call blocks the caller.
    pub(crate) blocking: Option<RecordId>,
    /// The optional mark of a var or a field that a start of its lifespan
    /// leaves as it was.
    pub(crate) kept: Option<RecordId>,
    /// The optional `std.store.log` record.
    pub(crate) log: Option<RecordId>,
    /// The optional `kept` field of `std.store.log`.
    pub(crate) log_kept: Option<FieldId>,
    /// The optional `std.store.keeping` enum cases.
    pub(crate) keeping: Option<Cases<Keeping>>,
    /// The optional source field of a graph edge.
    edge_from: Option<FieldId>,
    /// The optional target field of a graph edge.
    edge_to: Option<FieldId>,
    /// The marks of std.cli and std.http that say how a command and a route
    /// are written.
    pub(crate) surface: SurfaceRoles,
    /// The record of a view and the fields that state its layout.
    pub(crate) view: ViewRoles,
    /// The functions of std the checker computes, by their marks.
    pub(crate) ops: Given<Op>,
    /// The functions the checker gives and how.
    pub(crate) gives: Gives,
}

impl SurfaceRoles {
    fn of(model: &Given<ModelRole>) -> SurfaceRoles {
        SurfaceRoles {
            program: ModelRole::cli_program(model),
            program_options: ModelRole::cli_program_options(model),
            word: ModelRole::cli_word(model),
            word_name: ModelRole::cli_word_name(model),
            positional: ModelRole::cli_positional(model),
            group: ModelRole::cli_group(model),
            group_prefixed: ModelRole::cli_group_prefixed(model),
            env: ModelRole::cli_env(model),
            env_name: ModelRole::cli_env_name(model),
            service: ModelRole::http_service(model),
            headers: ModelRole::http_headers(model),
            headers_from: ModelRole::http_headers_from(model),
            route: ModelRole::http_route(model),
            route_path: ModelRole::http_route_path(model),
            route_method: ModelRole::http_route_method(model),
            bodiless: ModelRole::http_bodiless(model),
            query: ModelRole::http_query(model),
            header: ModelRole::http_header(model),
            header_name: ModelRole::http_header_name(model),
            body: ModelRole::http_body(model),
            status: ModelRole::http_status(model),
            status_code: ModelRole::http_status_code(model),
        }
    }
}

impl Vocab {
    /// Finds every role among the declarations of std, which `std` is the
    /// last layer of names of, with the functions std gives, and the
    /// functions the natives `claims` compute.
    ///
    /// # Errors
    /// std lacks a role, or has a variant with no case.
    pub(crate) fn find<R: Role>(std: &DeclaredFiles, claims: Claims<R>) -> Result<Vocab, StdError> {
        // Every function the checker computes is marked.
        let ops = std.given::<Op>()?;
        let model_fns = std.given::<ModelFn>()?;
        let history_fns = std.given::<HistoryFn>()?;
        let model = std.given::<ModelRole>()?;
        let interp = std.given::<InterpRole>()?;
        let core_natives = std.given::<CoreNative>()?;
        let natives = std.given::<R>()?;
        let attr = AttrRoles {
            record: ModelRole::attr(&model),
            on: ModelRole::attr_on(&model),
            repeatable: ModelRole::attr_repeatable(&model),
            conflicts: ModelRole::attr_conflicts(&model),
            reaches: ModelRole::attr_reaches(&model),
        };
        let step_of = StepOfRoles {
            record: ModelRole::step_of(&model),
            machine: ModelRole::step_of_machine(&model),
            on: ModelRole::step_of_on(&model),
        };
        let lifespan = LifespanRoles {
            record: ModelRole::lifespan(&model),
            ends: ModelRole::lifespan_ends(&model),
            cuts: ModelRole::lifespan_cuts(&model),
        };
        let keeping = match std.library_cases::<Keeping>() {
            Ok(cases) => Some(cases),
            Err(StdError::Missing { .. }) => None,
            Err(why) => return Err(why),
        };
        let delivers = DeliversRoles {
            record: ModelRole::delivers(&model),
            as_field: ModelRole::delivers_as(&model),
            cases: std.library_cases::<DeliveryMode>()?,
        };
        let wire = WireRoles {
            wire: InterpRole::wire(&interp),
            case: InterpRole::wire_case_field(&interp),
            name: InterpRole::wire_name(&interp),
            text: InterpRole::wire_name_text(&interp),
        };
        let gives = Gives::sorted(
            (&model_fns, &history_fns),
            (&core_natives, &natives),
            claims,
        );
        Ok(Vocab {
            now: ModelRole::now(&model),
            send: ModelRole::send(&model),
            the_one: ModelRole::the_one(&model),
            attr,
            step_of,
            lifespan,
            rests: ModelRole::rests(&model),
            rests_at: ModelRole::rests_at(&model),
            delivers,
            wire,
            law: InterpRole::law(&interp),
            upto: InterpRole::upto(&interp),
            upto_size: InterpRole::upto_size(&interp),
            holds_by: InterpRole::holds_by(&interp),
            holds_by_rules: InterpRole::holds_by_rules(&interp),
            met_by: InterpRole::met_by(&interp),
            met_by_answer: InterpRole::met_by_answer(&interp),
            held: ModelRole::held(&model),
            reads_held: ModelRole::reads_held(&model),
            rule_advice: ModelRole::rule_advice(&model),
            rule_advice_say: ModelRole::rule_advice_say(&model),
            observed: ModelRole::observed(&model),
            observed_by: ModelRole::observed_by(&model),
            observed_of: ModelRole::observed_of(&model),
            outside: ModelRole::outside(&model),
            outside_version: ModelRole::outside_version(&model),
            fact: ModelRole::fact(&model),
            component_refines: ModelRole::component_refines(&model),
            refines_of: ModelRole::refines_of(&model),
            timer: ModelRole::timer(&model),
            timer_after: ModelRole::timer_after(&model),
            limit: ModelRole::limit(&model),
            limit_most: ModelRole::limit_most(&model),
            detached: ModelRole::detached(&model),
            blocking: ModelRole::blocking(&model),
            kept: ModelRole::kept(&model),
            log: ModelRole::log(&model),
            log_kept: ModelRole::log_kept(&model),
            keeping,
            edge_from: ModelRole::edge_from(&model),
            edge_to: ModelRole::edge_to(&model),
            surface: SurfaceRoles::of(&model),
            view: ViewRoles {
                record: ModelRole::view(&model),
                of: ModelRole::view_of(&model),
                at: ModelRole::view_at(&model),
                shows: ModelRole::view_shows(&model),
                layout: ModelRole::view_layout(&model),
                word: ModelRole::cli_word(&model).zip(ModelRole::cli_word_name(&model)),
            },
            ops,
            gives,
        })
    }

    /// The moment var of a step (`now`).
    #[must_use]
    pub const fn now(&self) -> VarId {
        self.now
    }

    /// The records and fields a wire spells a member's name by.
    #[must_use]
    pub const fn wire(&self) -> WireRoles {
        self.wire
    }

    /// Whether `callee` is std's `send` effect.
    #[must_use]
    pub fn is_send(&self, callee: fair_terms::Callee) -> bool {
        callee.effect() == Some(self.send)
    }

    /// The std function marked with the computed operation `op`.
    #[must_use]
    pub fn op_fn(&self, op: Op) -> FnId {
        self.ops.required(op)
    }

    /// The computed operation `function` is marked with, where it is one.
    #[must_use]
    pub fn fn_op(&self, function: FnId) -> Option<Op> {
        self.ops.role(function.symbol())
    }

    /// The function the checker gives that `of` is, where it is one.
    #[must_use]
    pub fn given_fn(&self, of: FnId) -> Option<GivenFn> {
        self.gives.function(of)
    }

    /// The core function std's natives compute that `of` is, where it is one.
    #[must_use]
    pub fn core_native(&self, of: FnId) -> Option<CoreNative> {
        self.gives.core_native(of)
    }

    /// Whether `function` reads only the design's own nodes, which are the same in every state,
    /// so the design fixes its value at each argument.
    #[must_use]
    pub fn reads_model(&self, function: FnId) -> bool {
        matches!(self.gives.function(function), Some(GivenFn::Model(_)))
    }

    /// Whether the checker computes `function`: an [`Op`], or std's natives.
    #[must_use]
    pub fn computes(&self, function: FnId) -> bool {
        self.ops.role(function.symbol()).is_some()
            || matches!(
                self.gives.function(function),
                Some(GivenFn::CoreNative(_) | GivenFn::Native { .. })
            )
    }

    /// Whether the checker computes `function` or reads it off the design, and to the same
    /// value whatever its type parameters stand for.
    #[must_use]
    pub fn gives_at_any_type(&self, function: FnId) -> bool {
        let reads_type = self.fn_op(function).is_some_and(Op::reads_type);
        !reads_type && (self.computes(function) || self.reads_model(function))
    }

    /// Whether `function` reads the design being evaluated: a computed
    /// operation that reads the design's symbols, a model function, or a
    /// native that says so.
    #[must_use]
    pub fn reads_design(&self, function: FnId) -> bool {
        self.fn_op(function).is_some_and(Op::reads_design) || self.gives.reads_design(function)
    }

    /// The fields an edge of a graph leads from and to, where the library
    /// marks them.
    #[must_use]
    pub fn edge_fields(&self) -> Option<(FieldId, FieldId)> {
        Some((self.edge_from?, self.edge_to?))
    }

    /// The `std.store.log` record, where the library marks it.
    #[must_use]
    pub const fn log(&self) -> Option<RecordId> {
        self.log
    }

    /// The `kept` field of `std.store.log`, where the library marks it.
    #[must_use]
    pub const fn log_kept(&self) -> Option<FieldId> {
        self.log_kept
    }

    /// The `std.observed.fact` record, where the library marks it.
    #[must_use]
    pub const fn fact(&self) -> Option<RecordId> {
        self.fact
    }

    /// The `std.world.part_of` record and its `of` field, where the library marks them.
    #[must_use]
    pub const fn component_refines(&self) -> Option<(RecordId, FieldId)> {
        match (self.component_refines, self.refines_of) {
            (Some(record), Some(field)) => Some((record, field)),
            _ => None,
        }
    }

    /// The function `mark` marks a law, where it is a function's sound
    /// `via law`.
    #[must_use]
    pub(crate) fn law_of(&self, mark: Viewed<'_, AttrParts>) -> Option<FnId> {
        let Viewing::Sound(opened) = mark.0 else {
            return None;
        };
        let is_law = opened.parts.of()?.record == self.law;
        is_law.then(|| FnId::of(opened.terms.owner())).flatten()
    }
}

/// The functions std gives the checker, each by its mark.
#[derive(Clone, Debug)]
pub(crate) struct Gives {
    functions: BTreeMap<FnId, GivenFn>,
}

impl Diagnosed for Gives {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
}

impl Gives {
    /// What each function std marks is given as, read strictly through the
    /// typed role maps: a `ModelFn` reads the design, a `HistoryFn` its
    /// history, a `Run` function the run's value, and each core native and
    /// each function of `natives` are the natives', which read the design
    /// where `claims` says so.
    fn sorted<R: Role>(
        (model_fns, history_fns): (&Given<ModelFn>, &Given<HistoryFn>),
        (core_natives, natives): (&Given<CoreNative>, &Given<R>),
        claims: Claims<R>,
    ) -> Gives {
        let mut functions = BTreeMap::new();
        for &role in ModelFn::ALL {
            for function in model_fns.read_each::<FnId>(role) {
                functions.entry(function).or_insert(GivenFn::Model(role));
            }
        }
        for &role in HistoryFn::ALL {
            for function in history_fns.each(role) {
                functions.entry(function).or_insert(GivenFn::History(role));
            }
        }
        for &role in CoreNative::ALL {
            for function in core_natives.read_each::<FnId>(role) {
                functions
                    .entry(function)
                    .or_insert(GivenFn::CoreNative(role));
            }
        }
        for &role in R::ALL {
            let reads_design = claims.reads_design(role);
            for function in natives.read_each::<FnId>(role) {
                functions
                    .entry(function)
                    .or_insert(GivenFn::Native { reads_design });
            }
        }
        Gives { functions }
    }

    /// The function the checker gives that `of` is, where it is one.
    #[must_use]
    pub(crate) fn function(&self, of: FnId) -> Option<GivenFn> {
        self.functions.get(&of).copied()
    }

    /// The core function std's natives compute that `of` is, where it is one.
    #[must_use]
    pub(crate) fn core_native(&self, of: FnId) -> Option<CoreNative> {
        let GivenFn::CoreNative(native) = self.function(of)? else {
            return None;
        };
        Some(native)
    }

    /// Whether `function` reads the design being evaluated: the core's of
    /// the design's own nodes, or a native's that says so.
    #[must_use]
    pub(crate) fn reads_design(&self, function: FnId) -> bool {
        self.functions
            .get(&function)
            .is_some_and(|given| given.reads_design())
    }
}

/// A function of std whose value the checker gives, by what it reads.
#[derive(Clone, Copy, Debug)]
pub enum GivenFn {
    /// A core function std's natives compute.
    CoreNative(CoreNative),
    /// A function std's natives claim and compute.
    Native {
        /// Whether it reads the design being evaluated.
        reads_design: bool,
    },
    /// One that reads the design's own nodes.
    Model(ModelFn),
    /// One that reads when an occasion last took place.
    History(HistoryFn),
}

impl GivenFn {
    /// Whether it reads the design being evaluated, decided for each case.
    pub(crate) const fn reads_design(self) -> bool {
        match self {
            GivenFn::Model(_) => true,
            GivenFn::CoreNative(native) => native.reads_design(),
            GivenFn::Native { reads_design } => reads_design,
            GivenFn::History(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use fair_terms::Op;

    use super::{CoreNative, GivenFn};

    #[test]
    fn ops_and_core_natives_answer_reads_design_per_function() {
        assert!(Op::Sees.reads_design());
        assert!(!Op::Length.reads_design());
        assert!(!CoreNative::Reach.reads_design());
        assert!(!CoreNative::SpellWire.reads_design());
        assert!(!GivenFn::CoreNative(CoreNative::Reach).reads_design());
        assert!(!GivenFn::CoreNative(CoreNative::SpellWire).reads_design());
    }
}
