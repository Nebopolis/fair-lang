//! What the library's natives compute, read over std as it ships.

#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeSet;
use std::sync::Arc;

use fair_base::{FolderPath, Name};
use fair_interp::eval::Eval;
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::library::Delivered;
use fair_sema::model::Modelled;
use fair_sema::model::declared::kind;
use fair_value::{EvalValue, Evaluated};

/// `text`, after the file's first line, as the one file `a/x.fair` of a
/// design modelled over shipped std, interpreted with std's natives.
fn design(text: &str) -> Interpreted {
    let text = format!("# fair\n{text}");
    fair_deliver::fixture::design(&[("a/x.fair", &text)]).interpreted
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

#[derive(Debug)]
struct StubDelivered {
    group: FolderPath,
    public_member: FolderPath,
    private_member: FolderPath,
}

impl Delivered for StubDelivered {
    fn group_of(&self, folder: &FolderPath) -> Option<&FolderPath> {
        (*folder == self.public_member || *folder == self.private_member).then_some(&self.group)
    }

    fn member_of(&self, folder: &FolderPath) -> Option<&FolderPath> {
        if *folder == self.public_member {
            Some(&self.public_member)
        } else if *folder == self.private_member {
            Some(&self.private_member)
        } else {
            None
        }
    }

    fn public_of(&self, group: &FolderPath) -> Vec<&FolderPath> {
        if *group == self.group {
            vec![&self.public_member]
        } else {
            Vec::new()
        }
    }
}

#[test]
fn deliver_natives_report_folders_imports_and_deliverables() {
    let bare = fair_deliver::fixture::design(&[
        ("ws/pub_m/x.fair", "# fair\npub const k: int = 1\n"),
        ("ws/priv_m/x.fair", "# fair\npub const k: int = 2\n"),
        (
            "a/x.fair",
            "# fair\n\
             use ws.pub_m\n\
             use std.deliver\n\
             const all_folders: set[KIND[folder]] = deliver.folders\n\
             const a_imports: set[KIND[folder]] = deliver.imports(a)\n\
             const pub_group: KIND[folder]? = deliver.group_of(ws.pub_m)\n\
             const a_group: KIND[folder]? = deliver.group_of(a)\n\
             const priv_member: KIND[folder]? = deliver.member_of(ws.priv_m)\n\
             const ws_public: set[KIND[folder]] = deliver.public_of(deliver.group_of(ws.pub_m))\n\
             const no_public: set[KIND[folder]] = deliver.public_of(none)\n",
        ),
    ])
    .interpreted;
    let folder = |path: &str| path.parse::<FolderPath>().expect("folder path");
    let within = Interpreted::design(
        &bare,
        Arc::new(StubDelivered {
            group: folder("ws"),
            public_member: folder("ws/pub_m"),
            private_member: folder("ws/priv_m"),
        }),
    );
    let folders = within.folders().expect("design folders");
    let node = |path: &str| folders.value(&folder(path)).expect("folder node");

    assert_eq!(
        value_of(&within, "a_imports"),
        Ok(EvalValue::Set(BTreeSet::from([node("ws/pub_m")])))
    );
    assert_eq!(value_of(&within, "pub_group"), Ok(node("ws")));
    assert_eq!(value_of(&within, "a_group"), Ok(EvalValue::None));
    assert_eq!(value_of(&within, "priv_member"), Ok(node("ws/priv_m")));
    assert_eq!(
        value_of(&within, "ws_public"),
        Ok(EvalValue::Set(BTreeSet::from([node("ws/pub_m")])))
    );
    assert_eq!(
        value_of(&within, "no_public"),
        Ok(EvalValue::Set(BTreeSet::new()))
    );
    let Ok(EvalValue::Set(all)) = value_of(&within, "all_folders") else {
        panic!("all_folders evaluates to a set");
    };
    assert!(all.contains(&node("a")));
    assert!(all.contains(&node("ws/pub_m")));
    assert!(all.contains(&node("ws/priv_m")));
}
