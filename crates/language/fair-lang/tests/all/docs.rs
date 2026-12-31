//! Tests for `HeadedTarget` (unified file/folder docs deliverables), `FieldType::names()`,
//! `Design::covered_items` (item-level extraction decoupled from `.fair` sections), and
//! `Design::doc_diagrams` (state machines, type relations, and interaction flows).

#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeSet;

use fair_base::{DesignFile, DesignPath, Name, PartKey, RepoDir, RepoPath, TextFile};
use fair_edit::DesignTexts as _;
use fair_form::Format as _;
use fair_lang::{
    Covering, Declarations, Design, DesignText, Extension, FieldType, HeadedPath, HeadedTarget,
    KindDecl, KindField, KindName, Kinds, LayerName, Notes, PartKind, Std,
};

static EXCLUDE: KindField = KindField {
    name: fair_base::fixed!(Name, "exclude"),
    ty: FieldType::names(),
    about: "design items excluded from this doc",
};

static INDEXES: KindField = KindField {
    name: fair_base::fixed!(Name, "indexes"),
    ty: FieldType::names(),
    about: "sibling doc deliverables indexed here",
};

const GENRES: &[Name] = &[
    fair_base::fixed!(Name, "guide"),
    fair_base::fixed!(Name, "summary"),
];

static GENRE: KindField = KindField {
    name: fair_base::fixed!(Name, "kind"),
    ty: FieldType::choice(
        fair_base::fixed!(Name, "doc_kind"),
        GENRES,
        fair_base::fixed!(Name, "guide"),
    ),
    about: "what sort of page it is",
};

static ABOUT: KindField = KindField {
    name: fair_base::fixed!(Name, "about"),
    ty: FieldType::text(),
    about: "who reads it, and for what",
};

static DOC_TARGET: KindDecl<HeadedTarget, Covering> = KindDecl {
    name: fair_base::fixed!(KindName, "page"),
    about: "a Markdown file or folder of Markdown files",
    fields: &[&EXCLUDE, &INDEXES, &GENRE, &ABOUT],
    scope: Covering,
    form: HeadedTarget {
        extensions: &[fair_base::fixed!(Extension, "md")],
    },
    codes: &[],
};

fn doc_std() -> Std {
    let kinds = Kinds::new(vec![(
        &DOC_TARGET as &dyn fair_lang::AnyDecl,
        vec![fair_base::fixed!(LayerName, "document")],
    )])
    .expect("kinds load");
    let declarations = Declarations::new(kinds, Vec::new()).expect("declarations load");
    Std::load(&declarations).expect("std loads")
}

fn load_minted(std: &Std, files: &[(&str, &str)]) -> Design {
    let fair = files.iter().map(|(name, text)| {
        let path: DesignPath = name.parse().expect("path");
        let text = DesignText::read_bytes(text.as_bytes()).expect("design text");
        (DesignFile::fair(path), text)
    });
    let initial = Design::load(std, fair.collect());
    let minted = initial.minted(None).unwrap_or_else(|err| {
        let diag: Vec<String> = initial
            .check(Vec::new())
            .findings()
            .iter()
            .map(ToString::to_string)
            .collect();
        panic!("fmt mints ids: {err:?}\nfindings:\n{}", diag.join("\n"))
    });
    let fair = (initial.files().texts().iter())
        .filter(|(file, _)| file.as_fair().is_some())
        .map(|(file, text)| (DesignFile::from(file.clone()), text.clone()));
    let ids =
        (minted.files().get(&TextFile::Ids).cloned().flatten()).map(|ids| (DesignFile::IDS, ids));
    Design::load(std, fair.chain(ids).collect())
}

#[test]
fn headed_target_accepts_markdown_files_and_folders_and_rejects_wrong_extensions() {
    let std = doc_std();
    let design = load_minted(
        &std,
        &[(
            "project.fair",
            "# fair 1.0\n\
             deliver.page readme { path = \"../README.md\", covers = { item } }\n\
             deliver.page manual { path = \"../docs\", covers = { item } }\n\
             deliver.page trailing { path = \"../docs/sub/\", covers = { item } }\n\
             deliver.page bad_ext { path = \"../guide.txt\", covers = { item } }\n\
             pub record item { id: int }\n",
        )],
    );
    let shipped: Vec<HeadedPath> = design
        .deliverables()
        .of(&DOC_TARGET)
        .map(|d| d.ships().clone())
        .collect();
    assert_eq!(
        shipped,
        vec![
            HeadedPath::File(fair_base::fixed!(RepoPath, "README.md")),
            HeadedPath::Folder(fair_base::fixed!(RepoDir, "docs")),
            HeadedPath::Folder(fair_base::fixed!(RepoDir, "docs/sub")),
        ]
    );
    assert_eq!(design.deliverables().unplaced().len(), 1);
}

#[test]
fn a_deliverable_tells_the_words_and_the_texts_that_the_design_gave_it() {
    let design = load_minted(
        &doc_std(),
        &[(
            "project.fair",
            "# fair 1.0\n\
             deliver.page about {\n  path = \"../about.md\",\n  kind = summary,\n  \
             about = \"Somebody new.\",\n  covers = { item }\n}\n\
             deliver.page readme { path = \"../README.md\", covers = { item } }\n\
             pub record item { id: int }\n",
        )],
    );
    let about: Vec<Option<String>> = (design.deliverables().iter())
        .map(|one| one.text_by_field().remove(&ABOUT.name))
        .collect();
    assert_eq!(about, [Some("Somebody new.".to_owned()), None]);
    let chosen: Vec<Vec<(String, String)>> = (design.deliverables().iter())
        .map(|one| {
            let words = one.choices().into_iter();
            words
                .map(|(field, word)| (field.to_string(), word.to_string()))
                .collect()
        })
        .collect();
    let kind = |word: &str| vec![("kind".to_owned(), word.to_owned())];
    // The one that says nothing has the word that its kind sets.
    assert_eq!(chosen, [kind("summary"), kind("guide")]);
}

#[test]
fn names_field_resolves_exclude_and_indexes_and_covered_items_decouples_from_sections() {
    let std = doc_std();
    let design = load_minted(
        &std,
        &[(
            "project.fair",
            concat!(
                "# fair 1.0\n",
                "deliver.page guide {\n",
                "  path = \"../docs/guide.md\",\n",
                "  covers = { limits, secret, job },\n",
                "  exclude = { secret }\n",
                "}\n",
                "deliver.page overview {\n",
                "  path = \"../README.md\",\n",
                "  covers = { job },\n",
                "  indexes = { guide }\n",
                "}\n",
                "section limits\n",
                "pub const max_jobs: int = 32\n",
                "pub const secret: int = 7\n",
                "pub record job { id: int, total: int } where total ≥ 0\n",
                "  pub op next_id(self) → int = self.id + 1\n",
            ),
        )],
    );
    let deliverables: Vec<_> = design.deliverables().of(&DOC_TARGET).collect();
    assert_eq!(deliverables.len(), 2);
    let guide = deliverables[0];
    let overview = deliverables[1];

    // `exclude` removes `secret` while keeping `max_jobs` and `job` as independent items,
    // never emitting the `.fair` `section limits` header as an item.
    let excluded = guide.deliverable().names(&EXCLUDE);
    assert_eq!(excluded.len(), 1);
    let items = design
        .covered_items(guide.covered(), &excluded, &Notes::default())
        .expect("covered_items succeeds");
    let names: Vec<String> = items.iter().map(|i| i.label.to_string()).collect();
    assert_eq!(names, vec!["max_jobs", "job"]);
    assert!(items.iter().all(|i| i.kind != PartKind::Section));
    assert_eq!(items[0].group_hint.as_deref(), Some("limits"));
    assert_eq!(items[0].consts.len(), 1);
    assert_eq!(items[0].consts[0].stated.to_string(), "32");
    // `next_id` folds under `job`'s member_keys instead of becoming a separate top item.
    assert!(items[1].member_keys.len() >= 2);
    assert!(items[1].written.contains("next_id"));

    // `indexes` resolves to `guide`'s deliverable key.
    let indexed = overview.deliverable().names(&INDEXES);
    assert!(indexed.contains(&PartKey::Section(guide.deliverable().key)));
}

#[test]
fn doc_diagrams_extracts_machines_type_relations_and_flows() {
    let std = doc_std();
    let design = load_minted(
        &std,
        &[
            (
                "project.fair",
                concat!(
                    "# fair 1.0\n",
                    "deliver.page arch { path = \"../docs/arch.md\", covers = { core } }\n",
                ),
            ),
            (
                "core/core.fair",
                concat!(
                    "# fair\n",
                    "pub record base { id: int }\n",
                    "pub enum job_state = queued | running | done\n",
                    "pub record job { ...base, state: job_state }\n",
                    "pub enum ev = start | finish\n",
                    "pub machine lifecycle over job.state on ev initial queued terminal done otherwise refuse\n",
                    "  queued on start → running\n",
                    "  running on finish → done\n",
                    "pub fn helper(j: job) → int = j.id\n",
                    "pub fn entry(j: job) → int = helper(j)\n",
                ),
            ),
        ],
    );
    let arch = design
        .deliverables()
        .of(&DOC_TARGET)
        .next()
        .expect("arch deliverable");
    let items = design
        .covered_items(arch.covered(), &BTreeSet::new(), &Notes::default())
        .expect("items");
    let keys: BTreeSet<_> = items.iter().map(|item| item.key).collect();
    let diagrams = design.doc_diagrams(&keys);

    assert_eq!(diagrams.machines.len(), 1);
    assert_eq!(
        diagrams.machines[0].spec.states,
        vec!["queued", "running", "done"]
    );
    assert_eq!(diagrams.machines[0].spec.transitions.len(), 2);

    let job_rel = diagrams
        .types
        .iter()
        .find(|t| t.name == "core.job")
        .expect("job type relation");
    assert!(job_rel.spreads.iter().any(|(_, name)| name == "core.base"));
    assert!(
        job_rel
            .references
            .iter()
            .any(|(_, name)| name == "core.job_state")
    );

    assert!(
        diagrams
            .flows
            .iter()
            .any(|e| e.from.1 == "core.entry" && e.to.1 == "core.helper" && e.label == "calls"),
        "expected core.entry -> core.helper flow edge: {:?}",
        diagrams.flows
    );
}

/// The holes come of the text alone, so a page that names no more asks the
/// prover nothing.
#[test]
fn a_page_marks_what_rests_on_a_hole_with_no_goal_asked() {
    let std = doc_std().deciding_by(|_, _| panic!("a goal is asked"));
    let design = load_minted(
        &std,
        &[
            (
                "project.fair",
                concat!(
                    "# fair 1.0\n",
                    "deliver.page guide { path = \"../docs/guide.md\", covers = { core } }\n",
                ),
            ),
            (
                "core/core.fair",
                concat!(
                    "# fair\n",
                    "pub const quota: int = ?\n",
                    "pub fn is_over(used: int) → bool = used > quota\n",
                    "pub fn next(used: int) → int = used + 1\n",
                ),
            ),
        ],
    );
    let guide = design.deliverables().of(&DOC_TARGET).next().expect("guide");
    let items = design
        .covered_items(guide.covered(), &BTreeSet::new(), &Notes::default())
        .expect("items");
    let marks = [
        vec!["`core.quota`: provisional: rests on core.quota (hole)"],
        vec!["`core.is_over`: provisional: rests on core.quota (hole)"],
        vec![],
    ];
    let holes: Vec<Vec<String>> = items.iter().map(|item| design.holes_under(item)).collect();
    assert_eq!(holes, marks);
    let shown: Vec<Vec<String>> = (items.iter())
        .map(|item| design.provisional(item, guide.covered()))
        .collect();
    assert_eq!(shown, marks);
}
