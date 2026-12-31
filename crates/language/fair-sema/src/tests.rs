//! Unit tests of internal `fair-sema` formatting and helpers.

mod words;

use std::collections::BTreeSet;
use std::sync::Arc;

use fair_base::FolderPath;
use fair_syntax::{ConstDecl, FileIds, Language, NodeRef, Parsed};

use crate::form::Goes;
use crate::model::machine::{Frame, Guard, Step, StepBy};
use crate::model::place::{Place, Reach, Root};

fn sample_node() -> NodeRef {
    let language = Arc::new(Language::new());
    let mut ids = FileIds::design();
    let parsed = Parsed::read(
        &language,
        FolderPath::top().name(),
        &mut ids,
        [(
            "a/x.fair".to_owned(),
            FolderPath::top(),
            "# fair\nconst n: int = 1\n",
        )],
    );
    let (_, source) = parsed.sources().next().expect("one parsed file");
    source
        .file()
        .each::<ConstDecl>()
        .next()
        .expect("one const")
        .at()
}

fn step_with(to: Goes, writes: Reach) -> Step {
    Step {
        by: StepBy::Case(0),
        line: None,
        from: Ok(Box::default()),
        on: Ok(Box::default()),
        guard: Ok(Guard::ALWAYS),
        calls: Box::default(),
        stops_in: Box::default(),
        tested: Reach::NOTHING,
        reads: Reach::NOTHING,
        writes,
        to: Ok(to),
        answer: None,
        at: sample_node(),
        shadowed: false,
    }
}

#[test]
fn a_step_that_writes_nothing_keeps_every_place() {
    let state = Place::doer();
    let other = Place::at(Root::ANSWERING, &[]);

    let stays = step_with(Goes::STAY, Reach::NOTHING);
    assert_eq!(stays.frame(&state, &state), Frame::Kept);
    assert_eq!(stays.frame(&state, &other), Frame::Kept);

    let exits = step_with(Goes::EXIT, Reach::NOTHING);
    assert_eq!(exits.frame(&state, &state), Frame::Written);
    assert_eq!(exits.frame(&state, &other), Frame::Kept);

    let writes_other = step_with(
        Goes::STAY,
        Reach::of_places(BTreeSet::from([other.clone()])),
    );
    assert_eq!(writes_other.frame(&state, &state), Frame::Kept);
    assert_eq!(writes_other.frame(&state, &other), Frame::Written);
}

#[test]
fn named_calls_skip_locals_puns_fields_and_parameterized_functions() {
    use fair_core_ids::Ground as _;
    use fair_names::layer::{DeclaredFiles, Files};
    use fair_names::symbols::{FnId, Group as _, Routine};
    use fair_types::SignedFiles;

    use crate::calls::{Caller, Calls};

    #[derive(Debug)]
    struct StdGround;
    impl fair_core_ids::Ground<DeclaredFiles> for StdGround {
        fn ground(&self) -> &DeclaredFiles {
            fair_deliver::fixture::std()
                .interpreted()
                .model()
                .signed()
                .names()
        }
    }
    impl fair_core_ids::Ground<SignedFiles> for StdGround {
        fn ground(&self) -> &SignedFiles {
            fair_deliver::fixture::std().interpreted().model().signed()
        }
    }

    let text = "\
# fair
record box { size: int }
fn size → int = 1
fn take_one(k: int) → int = k
fn uses_param(size: int) → int = size
fn uses_local_match(x: int) → int
  | @size → size
fn uses_local_binder(xs: list[int]) → bool = ∀ size ∈ xs · size > 0
fn uses_pun(size: int) → box = box { size }
fn uses_bare_pun → box = box { size }
fn uses_pat_pun(b: box) → int
  | box { @size } → size
fn uses_field(x: box) → int = x.size
fn uses_param_fn_bare → int = take_one
fn uses_zero_arg → int = size
fn uses_param_fn_called → int = take_one(1)
";
    let std = Arc::new(StdGround);
    let std_names: &DeclaredFiles = std.ground();
    let mut ids = FileIds::design();
    let parsed = Parsed::read(
        fair_deliver::fixture::language(),
        FolderPath::top().name(),
        &mut ids,
        [(
            "a/x.fair".to_owned(),
            FolderPath::of([fair_base::fixed!(fair_base::Name, "a")]),
            text,
        )],
    );
    let files = Files::design(parsed, std_names.files());
    let (declared, left) = DeclaredFiles::design(&files, &std, &[]);
    let std_signed = Arc::clone(&std) as Arc<dyn fair_core_ids::Ground<SignedFiles>>;
    let signed = SignedFiles::design(declared, left.sign, std_signed);
    let calls = Calls::named(&files, &signed, left.unelaborated.calls, Calls::default());

    let symbols = signed.names().symbols();
    let fn_id = |name: &str| -> FnId {
        symbols
            .design_ids()
            .filter_map(FnId::of)
            .find(|id| symbols.get(id.symbol()).name().as_str() == name)
            .unwrap_or_else(|| panic!("missing fn {name}"))
    };
    let callees_of = |caller_name: &str| -> Vec<String> {
        let from = Caller::Body(Routine::Fn(fn_id(caller_name)));
        calls
            .callees(from)
            .into_iter()
            .map(|c| symbols.get(c.symbol()).name().as_str().to_owned())
            .collect()
    };

    let none: Vec<String> = Vec::new();
    assert_eq!(callees_of("uses_param"), none);
    assert_eq!(callees_of("uses_local_match"), none);
    assert_eq!(callees_of("uses_local_binder"), none);
    assert_eq!(callees_of("uses_pun"), none);
    assert_eq!(callees_of("uses_bare_pun"), none);
    assert_eq!(callees_of("uses_pat_pun"), none);
    assert_eq!(callees_of("uses_field"), none);
    assert_eq!(callees_of("uses_param_fn_bare"), none);
    assert_eq!(callees_of("uses_zero_arg"), vec!["size"]);
    assert_eq!(callees_of("uses_param_fn_called"), vec!["take_one"]);
}
