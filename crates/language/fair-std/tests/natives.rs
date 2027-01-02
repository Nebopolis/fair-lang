//! What the library's natives compute, read over std as it ships.

#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use fair_base::Name;
use fair_interp::eval::Eval;
use fair_interp::interp::interpreted::Interpreted;
use fair_sema::model::Modelled;
use fair_sema::model::declared::kind;
use fair_value::{EvalValue, Evaluated};

/// `text`, after the file's first line, as the one file `a/x.fair` of a
/// design modelled over shipped std, interpreted with std's natives.
fn design(text: &str) -> Interpreted {
    let text = format!("# fair\n{text}");
    fair_std::fixture::design(&[("a/x.fair", &text)]).interpreted
}

/// The value of the const `name` of the folder `a` of the design `within`
/// interprets.
fn value_of(within: &Interpreted, constant: &str) -> Evaluated {
    let model: &Modelled = within.model();
    let name = constant.parse::<Name>().expect("a name");
    let constant = (model.declared_by_design::<kind::Const>())
        .find(|declared| *declared.name() == name)
        .expect("the const");
    let mut eval = Eval::over(within);
    let value = constant.sound().expect("the const has a sound body");
    eval.value(value.root())
        .map(fair_sema::model::value::ModelValue::into_raw)
        .map_err(fair_sema::model::value::ModelNoValue::into_raw)
}

#[test]
fn the_path_of_a_file_under_a_dir_is_the_dir_path_joined_with_its_own() {
    let text = "use std.paths { path, path_text }\nuse std.store\nrecord lock { holder: text }\n\
                store.dir state { path = \".fair\" }\n\
                store.file held { path = \"{{lock}}.json\", under = state, holds = lock }\n\
                const p: path = store.path_of(held)\n\
                const q: path = \".fair/{{lock}}.json\"\n\
                const t: text = path_text(p)\n";
    let within = design(text);
    assert_eq!(value_of(&within, "p"), value_of(&within, "q"));
    assert_eq!(
        value_of(&within, "t"),
        Ok(EvalValue::Text(Box::from(".fair/{lock}.json")))
    );
}

#[test]
fn a_name_is_spelled_as_the_wire_case_its_holder_carries_spells_it() {
    let text = "use std.wire { name_of, wire }\n\
                enum mode = native | tooled_mode\n  via wire { case = pascal }\n\
                enum tool = brief | in_progress\n  via wire { case = screaming_kebab }\n\
                enum plain = one | two_words\n\
                const a: text = name_of(mode.tooled_mode)\n\
                const b: text = name_of(tool.in_progress)\n\
                const c: text = name_of(plain.two_words)\n";
    let within = design(text);
    assert_eq!(
        value_of(&within, "a"),
        Ok(EvalValue::Text(Box::from("TooledMode")))
    );
    assert_eq!(
        value_of(&within, "b"),
        Ok(EvalValue::Text(Box::from("IN-PROGRESS")))
    );
    assert_eq!(
        value_of(&within, "c"),
        Ok(EvalValue::Text(Box::from("two_words")))
    );
}
