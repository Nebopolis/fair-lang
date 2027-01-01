//! Std the core does not read: one that lacks what the core knows by role,
//! marks a word no vocabulary claims, or hides a name of core.

use crate::common::{NO_CLAIMS, NoComputes, core, core_files, design, language, std};
use fair_base::Name;
use fair_lang_base::Diags;
use fair_names::marks::{Role as _, Words};
use fair_names::standard::{StdError, StdFiles};
use fair_sema::model::StdModel;
use fair_sema::std_items::CORE_WORDS;
use fair_sema::std_items::role::ModelRole;

/// Std of `core`'s text and `more`.
fn read(
    core: &str,
    more: Option<(&'static str, &'static str)>,
) -> Result<StdModel<NoComputes>, StdError> {
    let more: Vec<_> = more.into_iter().collect();
    fair_elab::std(language(), &core_files(core, &more), NO_CLAIMS)
}

/// Why std of `core`'s text and `more` does not read, where it does not.
fn fails(core: &str, more: Option<(&'static str, &'static str)>) -> Option<StdError> {
    read(core, more).err()
}

/// The words of every vocabulary the core's text marks: the core's own and
/// the wire's cases, which fair-std declares.
fn words() -> Vec<Words> {
    CORE_WORDS
        .iter()
        .chain(fair_std::words())
        .copied()
        .collect()
}

#[test]
fn std_that_lacks_a_role_the_checker_reads_does_not_declare() {
    let bare = "deliver".parse::<Name>().expect("a name");
    let mut files = StdFiles::new(bare.clone());
    let core = "core".parse::<Name>().expect("a name");
    files
        .module(core, "# fair\nrecord int {}\n  given int\n")
        .expect("unique module");
    files.module(bare, "# fair\n").expect("unique module");
    let declared = fair_elab::std(language(), &files, NO_CLAIMS);
    assert!(matches!(declared, Err(StdError::Missing { .. })));
}

#[test]
fn std_that_leaves_a_computed_function_unmarked_does_not_load() {
    // The core with `trim` unmarked, though the checker computes it.
    let trim = "fn trim(t: text) → text\n  given trim\n";
    let unmarked = core().replacen(trim, "fn trim(t: text) → text\n", 1);
    assert!(matches!(
        fails(&unmarked, None),
        Some(StdError::Missing { word: "trim", .. })
    ));
}

#[test]
fn std_that_leaves_the_wire_spelling_unmarked_does_not_load() {
    // `std.wire` with `spell_wire` unmarked, though `fair-std` computes it.
    let deliver = fair_deliver::fixture::module().expect("test kinds");
    let result = fair_std::fixture::read_with_module_edit(language(), deliver, "wire", |text| {
        let spell = "fn spell_wire(case: wire_case, written: text) → text\n  given spell_wire\n";
        assert!(text.contains(spell));
        text.replacen(
            spell,
            "fn spell_wire(case: wire_case, written: text) → text\n",
            1,
        )
    });
    assert!(matches!(
        result,
        Err(StdError::Missing {
            word: "spell_wire",
            ..
        })
    ));
}

#[test]
fn a_bare_module_that_std_does_not_hold_does_not_load() {
    let bare = "deliver".parse::<Name>().expect("a name");
    let mut files = StdFiles::new(bare);
    for (module, text) in fair_std::fixture::core() {
        files.module(module, text).expect("unique module");
    }
    let declared = fair_elab::std(language(), &files, NO_CLAIMS);
    assert!(matches!(
        declared,
        Err(StdError::NoModule(module)) if module.as_str() == "deliver"
    ));
}

#[test]
fn a_mark_no_vocabulary_claims_is_a_fault_of_the_marks() {
    let marked = format!("{}fn extra(x: int) → int\n  given extra\n", core());
    let std = read(&marked, None).expect("std reads");
    let faults: Vec<_> = std.model().mark_faults(&words()).collect();
    assert_eq!(faults.len(), 1);
    let clean = read(&core(), None).expect("std reads");
    assert_eq!(clean.model().mark_faults(&words()).count(), 0);
}

#[test]
fn std_that_hides_a_name_of_core_does_not_load() {
    let shadows = fails(&core(), Some(("text", "# fair\n")));
    assert!(matches!(
        shadows,
        Some(StdError::Shadows { module, declaration, hidden })
            if module.as_str() == "text" && declaration.as_str() == "text" && hidden.as_str() == "core"
    ));
    let shadows = fails(&core(), Some(("discharge", "# fair\n")));
    assert!(matches!(
        shadows,
        Some(StdError::Shadows { module, declaration, hidden })
            if module.as_str() == "discharge" && declaration.as_str() == "discharge" && hidden.as_str() == "language"
    ));
}

#[test]
fn a_word_in_two_vocabularies_is_claimed_twice() {
    let mut words = words();
    words.push(ModelRole::WORDS);
    let marked = read(&core(), None).expect("std reads");
    let faults = marked.model().mark_faults(&words).count();
    assert!(faults > 0);
}

#[test]
fn marking_a_fn_with_a_record_only_word_is_one_names_mark_fault() {
    let marked = format!("{}fn bad_mark(x: int) → int\n  given observed\n", core());
    let std = read(&marked, None).expect("std reads");
    let faults: Vec<_> = std.model().mark_faults(&words()).collect();
    assert_eq!(faults.len(), 1);
    let diags: Vec<_> = Diags::of(&faults).into_iter().collect();
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].code().to_string(), "names.mark");
    let what = diags[0].what().to_string();
    assert!(
        what.contains("record"),
        "expected finding to say the word is for a record: {what}"
    );
}

#[test]
fn std_that_removes_the_law_mark_does_not_load() {
    let law = "record law {}\n  given law\n";
    assert!(core().contains(law));
    let unmarked = core().replacen(law, "record law {}\n", 1);
    assert!(matches!(
        fails(&unmarked, None),
        Some(StdError::Missing { word: "law", .. })
    ));
}

#[test]
fn std_that_removes_a_store_mark_does_not_load() {
    let deliver = fair_deliver::fixture::module().expect("test kinds");
    let result = fair_std::fixture::read_with_module_edit(language(), deliver, "store", |text| {
        assert!(text.contains(" given file_path"));
        text.replacen(" given file_path", "", 1)
    });
    assert!(matches!(
        result,
        Err(StdError::Missing {
            word: "file_path",
            ..
        })
    ));
}

#[test]
fn std_with_wire_case_missing_or_extra_variant_does_not_load() {
    let deliver = fair_deliver::fixture::module().expect("test kinds");
    let missing = fair_std::fixture::read_with_module_edit(language(), deliver, "wire", |text| {
        assert!(text.contains("snake | "));
        text.replacen("snake | ", "", 1)
    });
    assert!(matches!(
        missing,
        Err(StdError::MissingVariant {
            of: "wire_case",
            variant: "snake",
        })
    ));

    let deliver = fair_deliver::fixture::module().expect("test kinds");
    let extra = fair_std::fixture::read_with_module_edit(language(), deliver, "wire", |text| {
        assert!(text.contains("snake | "));
        text.replacen("snake | ", "snake | bogus | ", 1)
    });
    assert!(matches!(
        extra,
        Err(StdError::Extra {
            of: "wire_case",
            variant,
        }) if variant.as_str() == "bogus"
    ));
}

#[test]
fn adding_a_module_twice_to_std_files_is_a_load_error() {
    let bare = "deliver".parse::<Name>().expect("a name");
    let mut files = StdFiles::new(bare);
    let extra = "extra".parse::<Name>().expect("a name");
    files.module(extra.clone(), "# fair\n").expect("first add");
    let err = files
        .module(extra, "# fair\n")
        .expect_err("second add must fail");
    assert!(matches!(
        err,
        StdError::DuplicateModule(name) if name.as_str() == "extra"
    ));
}

#[test]
fn design_given_run_optional_mark_and_non_declaring_given_are_names_mark_faults() {
    let run_design = design(
        std(),
        &[("a/x.fair", "# fair\nfn mine(x: int) → int\n  given run\n")],
    );
    let run_diags: Vec<_> = run_design.diags().into_iter().collect();
    assert_eq!(run_diags.len(), 1, "unexpected diags: {run_diags:?}");
    assert_eq!(run_diags[0].code().to_string(), "names.mark");

    let optional_design = design(
        std(),
        &[("a/x.fair", "# fair\nrecord obs {}\n  given observed\n")],
    );
    let optional_diags: Vec<_> = optional_design.diags().into_iter().collect();
    assert_eq!(
        optional_diags.len(),
        1,
        "unexpected diags: {optional_diags:?}"
    );
    assert_eq!(optional_diags[0].code().to_string(), "names.mark");

    let line_design = design(
        std(),
        &[(
            "a/x.fair",
            "# fair\ncomponent s\ncomponent t\nrecord m {}\nflow s → t { m }\n  given observed\n",
        )],
    );
    let line_diags: Vec<_> = line_design.diags().into_iter().collect();
    assert_eq!(line_diags.len(), 1, "unexpected diags: {line_diags:?}");
    assert_eq!(line_diags[0].code().to_string(), "names.mark");
    assert!(
        line_diags[0]
            .what()
            .to_string()
            .contains("declares nothing"),
        "unexpected message: {}",
        line_diags[0].what()
    );
}

#[test]
fn design_declaring_std_language_name_is_refused() {
    let built = design(std(), &[("a/x.fair", "# fair\nenum node_kind = a | b\n")]);
    let diags: Vec<_> = built.diags().into_iter().collect();
    assert_eq!(diags.len(), 1, "unexpected diags: {diags:?}");
    assert_eq!(diags[0].code().to_string(), "names.clash");
    let what = diags[0].what().to_string();
    assert!(
        what.contains("node_kind"),
        "expected finding to name `node_kind`: {what}"
    );
}

#[test]
fn design_declaring_std_core_fn_reports_clash_with_std_core() {
    let built = design(
        std(),
        &[("a/x.fair", "# fair\nfn trim(x: int) → int = x\n")],
    );
    let diags: Vec<_> = built.diags().into_iter().collect();
    assert_eq!(diags.len(), 1, "unexpected diags: {diags:?}");
    assert_eq!(diags[0].code().to_string(), "names.clash");
    let what = diags[0].what().to_string();
    assert!(
        what.contains("trim"),
        "expected finding to name `trim`: {what}"
    );
}
