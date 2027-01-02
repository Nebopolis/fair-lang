//! Which calls a design's interpretation computes once for every session
//! over it, counted by a native function that reads the design.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use fair_base::{FolderPath, Name};
use fair_interp::eval::Eval;
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::library::{Evaluating, NativeCall, Natives, claims_of};
use fair_lang_derive::Role;
use fair_names::standard::{StdError, StdFiles};
use fair_sema::model::StdModel;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::std_items::role::CoreNative;
use fair_syntax::{FileIds, Parsed};
use fair_value::{EvalValue, Evaluated};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
#[role(fn)]
enum ProbeFn {
    Ping,
}

#[derive(Debug)]
struct CountedNatives {
    asked: Arc<AtomicUsize>,
}

impl Natives for CountedNatives {
    type Computes = ProbeFn;
    type Reads = ();

    fn reads_design(_: ProbeFn) -> bool {
        true
    }

    fn reads(&self, _: &StdModel<ProbeFn>) -> Result<(), StdError> {
        Ok(())
    }

    fn call(
        &self,
        _: ProbeFn,
        _: Declared<'_, kind::Fn>,
        (): &(),
        _: NativeCall<'_>,
        _: &mut dyn Evaluating,
    ) -> Evaluated {
        self.asked.fetch_add(1, Ordering::Relaxed);
        Ok(EvalValue::Truth(true))
    }

    fn call_core(
        &self,
        _: CoreNative,
        (): &(),
        call: NativeCall<'_>,
        _: &mut dyn Evaluating,
    ) -> Evaluated {
        Err(call.outside())
    }
}

/// Loads `text` (after `# fair\n`) over std's core and a `probe` module whose
/// native `ping(int) → bool` increments and returns `asked`.
fn interpreted_with_counter(text: &str) -> (Interpreted, Arc<AtomicUsize>) {
    let bare = fair_base::fixed!(Name, "probe");
    let mut files = StdFiles::new(bare.clone());
    for (module, source) in fair_std::fixture::core() {
        files.module(module, source).expect("core module");
    }
    files
        .module(bare, "# fair\nfn ping(x: int) → bool\n  given ping\n")
        .expect("probe module");
    let language = fair_std::fixture::language();
    let ground = Arc::new(
        fair_elab::std(language, &files, claims_of::<CountedNatives>()).expect("std reads"),
    );
    let asked = Arc::new(AtomicUsize::new(0));
    let std = Interpreted::std(
        &ground,
        CountedNatives {
            asked: Arc::clone(&asked),
        },
    )
    .expect("std interprets");
    let full = format!("# fair\n{text}");
    let mut ids = FileIds::design();
    let parsed = Parsed::read(
        language,
        FolderPath::top().name(),
        &mut ids,
        [(
            "a/x.fair".to_owned(),
            "a".parse::<FolderPath>().expect("folder"),
            full.as_str(),
        )],
    );
    let built = fair_elab::design(&ground, &[], parsed);
    (Interpreted::bare(built.model, &std), asked)
}

/// How many times `probe.ping` is called while the consts `names` of `text`
/// are each evaluated in a session of its own, each of which is true.
fn asked(text: &str, names: &[&str]) -> usize {
    let (within, count) = interpreted_with_counter(text);
    for name in names {
        assert_eq!(
            value_of(&within, name),
            Ok(EvalValue::Truth(true)),
            "{name}"
        );
    }
    count.load(Ordering::Relaxed)
}

/// The value of the const `name` in a session of its own.
fn value_of(within: &Interpreted, name: &str) -> Evaluated {
    let name = name.parse::<Name>().expect("a name");
    let constant = (within.model().declared_by_design::<kind::Const>())
        .find(|declared| *declared.name() == name)
        .expect("the const");
    let value = constant.sound().expect("the const has a sound body");
    Eval::over(within)
        .value(value.root())
        .map(fair_sema::model::value::ModelValue::into_raw)
        .map_err(fair_sema::model::value::ModelNoValue::into_raw)
}

#[test]
fn a_call_of_a_declarative_function_at_one_argument_is_computed_once_for_every_session() {
    let text = "fn alone(n: int) → bool = probe.ping(n)\n\
        const first: bool = alone(1)\n\
        const again: bool = alone(1) ∧ alone(1)\n";
    assert_eq!(asked(text, &["first", "again"]), 1);
}

#[test]
fn a_function_that_reads_a_var_or_now_is_computed_at_each_call() {
    let text = "var tally: int\n\
        fn passed(deadline: time?) = deadline = none ∨ deadline ≤ now\n\
        fn by_var(n: int) → bool = probe.ping(n) ∨ tally > 0\n\
        fn by_now(n: int) → bool = probe.ping(n) ∨ passed(none)\n\
        const first: bool = by_var(1) ∧ by_now(1)\n\
        const again: bool = by_var(1) ∧ by_now(1)\n";
    assert_eq!(asked(text, &["first", "again"]), 4);
}

#[test]
fn a_records_declared_values_are_evaluated_once_through_the_range_memo() {
    let text = "var tally: int\n\
        fn by_var(n: int) → bool = probe.ping(n) ∨ tally > 0\n\
        record item { ok: bool }\n\
        const one: item = item { ok = by_var(1) }\n";
    let (within, count) = interpreted_with_counter(text);
    let record_name = fair_base::fixed!(Name, "item");
    let record = within
        .model()
        .declared_by_design::<kind::Record>()
        .find(|decl| *decl.name() == record_name)
        .expect("record item");
    let first: Vec<_> = within.declared_values(record).collect();
    let after_first = count.load(Ordering::Relaxed);
    let second: Vec<_> = within.declared_values(record).collect();
    let after_second = count.load(Ordering::Relaxed);
    assert_eq!(first.len(), 1);
    assert_eq!(second.len(), 1);
    assert_eq!(first[0].0, second[0].0);
    assert_eq!(after_first, 1);
    assert_eq!(after_second, 1);
}
