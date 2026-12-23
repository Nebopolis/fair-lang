//! Which calls a design's interpretation computes once for every session
//! over it, counted by the deliverables a call reads.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use fair_base::{FolderPath, Name};
use fair_interp::eval::Eval;
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::library::Delivered;
use fair_sema::model::declared::kind;
use fair_value::{EvalValue, Evaluated};

use crate::common::design;

/// Deliverables that place no folder in a group, and count each ask.
#[derive(Debug, Default)]
struct Counted {
    asked: AtomicUsize,
}

impl Delivered for Counted {
    fn group_of(&self, _: &FolderPath) -> Option<&FolderPath> {
        self.asked.fetch_add(1, Ordering::Relaxed);
        None
    }

    fn member_of(&self, _: &FolderPath) -> Option<&FolderPath> {
        None
    }

    fn public_of(&self, _: &FolderPath) -> Vec<&FolderPath> {
        Vec::new()
    }
}

/// How many times the deliverables are asked a folder's group while the
/// consts `names` of the design `text` are each evaluated in a session of
/// its own, each of which is true.
fn asked(text: &str, names: &[&str]) -> usize {
    let text = format!("# fair\nuse std.deliver\n{text}");
    let bare = design(&[("a/x.fair", &text)]);
    let counted = Arc::new(Counted::default());
    let delivered: Arc<dyn Delivered> = Arc::clone(&counted) as Arc<dyn Delivered>;
    let within = Interpreted::design(bare.interpreted(), delivered);
    for name in names {
        assert_eq!(
            value_of(&within, name),
            Ok(EvalValue::Truth(true)),
            "{name}"
        );
    }
    counted.asked.load(Ordering::Relaxed)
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
    let text = "fn alone(f: KIND[folder]) → bool = deliver.group_of(f) = none\n\
        const first: bool = alone(a)\n\
        const again: bool = alone(a) ∧ alone(a)\n";
    assert_eq!(asked(text, &["first", "again"]), 1);
}

#[test]
fn a_function_that_reads_a_var_or_now_is_computed_at_each_call() {
    let text = "use std.clock\nvar tally: int\n\
        fn by_var(f: KIND[folder]) → bool = deliver.group_of(f) = none ∨ tally > 0\n\
        fn by_now(f: KIND[folder]) → bool = deliver.group_of(f) = none ∨ clock.passed(none)\n\
        const first: bool = by_var(a) ∧ by_now(a)\n\
        const again: bool = by_var(a) ∧ by_now(a)\n";
    assert_eq!(asked(text, &["first", "again"]), 4);
}

#[test]
fn a_records_declared_values_are_evaluated_once_through_the_range_memo() {
    let text = "# fair\nuse std.deliver\nvar tally: int\n\
        fn by_var(f: KIND[folder]) → bool = deliver.group_of(f) = none ∨ tally > 0\n\
        record item { ok: bool }\n\
        const one: item = item { ok = by_var(a) }\n";
    let bare = design(&[("a/x.fair", text)]);
    let counted = Arc::new(Counted::default());
    let delivered: Arc<dyn Delivered> = Arc::clone(&counted) as Arc<dyn Delivered>;
    let within = Interpreted::design(bare.interpreted(), delivered);
    let record_name = fair_base::fixed!(Name, "item");
    let record = within
        .model()
        .declared_by_design::<kind::Record>()
        .find(|decl| *decl.name() == record_name)
        .expect("record item");
    let first: Vec<_> = within.declared_values(record).collect();
    let after_first = counted.asked.load(Ordering::Relaxed);
    let second: Vec<_> = within.declared_values(record).collect();
    let after_second = counted.asked.load(Ordering::Relaxed);
    assert_eq!(first.len(), 1);
    assert_eq!(second.len(), 1);
    assert_eq!(first[0].0, second[0].0);
    assert_eq!(after_first, 1);
    assert_eq!(after_second, 1);
}
