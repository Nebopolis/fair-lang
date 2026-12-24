//! The crate's promises, at its public interface.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeMap;

use crate::{EntrySet, FoundPath};
use fair_base::{
    Decimal, DeliverablePlace, DesignFile, DesignHome, DesignPath, Digits, FolderPath, KeptFolder,
    Name, NamedPath, OutOfRange, PartKey, Refusing, RepoDir, RepoEntry, RepoPath, Sign, Word as _,
};

/// The digits `text` writes, each of `0` to `9`.
fn digits(text: &str) -> Result<Digits, OutOfRange> {
    Digits::read(text).expect("a run of digits")
}

/// The number written as `whole`, `.fraction` and `e-exponent`.
fn written(whole: &str, fraction: Option<&str>, exponent: Option<&str>) -> Decimal {
    let fraction = fraction.map(|f| digits(f).expect("digits that fit"));
    let exponent = exponent.map(|e| (Sign::Minus, digits(e).expect("digits that fit")));
    Decimal::written(digits(whole).expect("digits that fit"), fraction, exponent)
        .expect("a number that fits")
}

#[test]
fn a_literal_keeps_how_it_is_written() {
    let half = written("0", Some("50"), None);
    assert_eq!(half.to_string(), "0.50");

    let small = written("2", Some("5"), Some("3"));
    assert_eq!(small.to_string(), "2.5e-3");

    assert_eq!(written("007", None, None), written("7", None, None));
    assert_ne!(written("1", Some("0"), None), written("1", None, None));
    assert_eq!(digits(&"1".repeat(40)), Err(OutOfRange));
    for refused in ["", "1_0", "+1", "1.0"] {
        assert_eq!(Digits::read(refused), None, "{refused:?}");
    }
}

#[test]
fn a_nonzero_alias_preserves_its_sign_and_width() {
    for sign in ["U", "I"] {
        for width in ["8", "16", "32", "64", "128", "size"] {
            let name = format!("NonZero{sign}{width}");
            let alias = name
                .parse::<fair_base::NonZeroInt>()
                .expect("integer alias");
            assert_eq!(alias.to_string(), name);
        }
    }
    for other in ["String", "u32", "NonZero", "NonZeroU24", "NonZeroBool"] {
        assert!(other.parse::<fair_base::NonZeroInt>().is_err(), "{other}");
    }
}

#[test]
fn a_name_is_a_word_that_starts_with_a_letter_and_shows_bare() {
    let shown = |word: &str| word.parse::<Name>().ok().map(|name| name.to_string());
    assert_eq!(shown("held"), Some("held".into()));
    assert_eq!(shown("record"), Some("record".into()));
    assert_eq!(Name::run("of_2(x)"), "of_2");
    for refused in ["2x", "_x", "a-b", ""] {
        assert_eq!(shown(refused), None, "{refused}");
    }
}

#[test]
fn every_place_of_a_design_is_a_repository_path_that_holds_the_step_rule() {
    for refused in ["a/../b", "a//b", "a\tb", "/a", "a/", "a/./b"] {
        assert!(refused.parse::<RepoPath>().is_err(), "{refused:?}");
    }
    for refused in ["a\tb.fair", "my-folder/b.fair", ".fair", "a/b.txt"] {
        assert!(refused.parse::<DesignPath>().is_err(), "{refused:?}");
    }
    assert!("a\\b.fair".parse::<DesignPath>().is_ok());
    let path: DesignPath = "jobs/runner.fair".parse().expect("a design path");
    assert_eq!(RepoPath::from(&path).as_str(), "design/jobs/runner.fair");
    assert_eq!(
        DesignFile::in_repo(&RepoPath::from(&path)),
        Some(DesignFile::fair(path.clone()))
    );
    let folder = path.folder().clone();
    let (jobs, design) = (RepoDir::from(&folder), RepoDir::from(&FolderPath::top()));
    assert_eq!(jobs.to_string(), "design/jobs/");
    assert!(jobs.lies_in(&design) && design.lies_in(&design) && !design.lies_in(&jobs));
    assert_eq!(FolderPath::in_repo(&jobs), Some(folder.clone()));
    for part in [PartKey::Folder(FolderPath::top()), PartKey::Folder(folder)] {
        let word = part.word().to_string();
        assert_eq!(word.parse::<PartKey>(), Ok(part));
    }
}

#[test]
fn a_directory_lists_the_files_under_it_and_no_file_beside_it() {
    let files: BTreeMap<RepoPath, &'static str> =
        ["design-x", "design/a.fair", "design/b/c.fair", "designer"]
            .into_iter()
            .map(|path| (path.parse().expect("a path"), ""))
            .collect();
    let design = RepoDir::from(&FolderPath::top());
    let listed: Vec<&str> = design
        .within(&files)
        .map(|(path, _)| path.as_str())
        .collect();
    assert_eq!(listed, ["design/a.fair", "design/b/c.fair"]);
    let named = |text: &str| {
        let named: NamedPath = text.parse().expect("a path");
        named.among(&files).expect("the files read")
    };
    assert_eq!(
        named("design/b"),
        FoundPath::Dir(fair_base::fixed!(RepoDir, "design/b"))
    );
    assert!(
        "design/b"
            .parse::<NamedPath>()
            .expect("a path")
            .is_dir(&files)
            .expect("the files read")
    );
    assert_eq!(
        named("design/a.fair"),
        FoundPath::File("design/a.fair".parse().expect("a path"))
    );
    assert!(
        !"design/a.fair"
            .parse::<NamedPath>()
            .expect("a path")
            .is_dir(&files)
            .expect("the files read")
    );
    for absent in ["design/x.fair", "desig"] {
        assert_eq!(
            named(absent),
            FoundPath::Absent(absent.parse().expect("a path"))
        );
    }
    let mut entries = EntrySet::default();
    entries.insert(&RepoEntry::File("design/a.fair".parse().expect("a path")));
    entries.extend(&[RepoEntry::Dir(fair_base::fixed!(RepoDir, "design/b"))]);
    assert!(entries.covers(&"design/a.fair".parse().expect("a path")));
    assert!(entries.covers(&"design/b/c.fair".parse().expect("a path")));
    assert!(!entries.covers(&"design/x.fair".parse().expect("a path")));
}

#[test]
fn a_deliverable_lies_outside_the_kept_folders_except_an_ephemeral_plain_folder_under_the_shared() {
    for (path, ephemeral, plain_refused, code_refused) in [
        ("", false, None, None),
        ("docs", false, None, None),
        (".fairer", false, None, None),
        (
            "design",
            false,
            Some(KeptFolder::Design),
            Some(KeptFolder::Design),
        ),
        (
            "design",
            true,
            Some(KeptFolder::Design),
            Some(KeptFolder::Design),
        ),
        (
            "design/docs",
            false,
            Some(KeptFolder::Design),
            Some(KeptFolder::Design),
        ),
        (
            "design/docs",
            true,
            Some(KeptFolder::Design),
            Some(KeptFolder::Design),
        ),
        (
            ".fair",
            false,
            Some(KeptFolder::Shared),
            Some(KeptFolder::Shared),
        ),
        (
            ".fair",
            true,
            Some(KeptFolder::Shared),
            Some(KeptFolder::Shared),
        ),
        (
            ".fair/verify",
            false,
            Some(KeptFolder::Shared),
            Some(KeptFolder::Shared),
        ),
        (".fair/verify", true, None, Some(KeptFolder::Shared)),
    ] {
        let dir = RepoDir::named(path).unwrap_or(RepoDir::TOP);
        assert_eq!(
            KeptFolder::refuses(
                DeliverablePlace::PlainFolder(&dir),
                ephemeral,
                &DesignHome::default()
            ),
            plain_refused.map(Refusing::Kept),
            "plain {path} (ephemeral={ephemeral})"
        );
        assert_eq!(
            KeptFolder::refuses(
                DeliverablePlace::CodeFolder(&dir),
                ephemeral,
                &DesignHome::default()
            ),
            code_refused.map(Refusing::Kept),
            "code {path} (ephemeral={ephemeral})"
        );
    }
    for (path, expected) in [
        ("guide.md", None),
        ("design/guide.md", Some(KeptFolder::Design)),
        (".fair/guide.md", Some(KeptFolder::Shared)),
    ] {
        let page: RepoPath = path.parse().expect("a path");
        assert_eq!(
            KeptFolder::refuses(DeliverablePlace::File(&page), false, &DesignHome::default()),
            expected.map(Refusing::Kept),
            "{path}"
        );
        assert_eq!(
            KeptFolder::refuses(DeliverablePlace::File(&page), true, &DesignHome::default()),
            expected.map(Refusing::Kept),
            "{path}"
        );
    }
}

#[test]
fn a_deliverable_lies_outside_its_designs_own_folder_wherever_that_sits() {
    for home in ["models/design", "a/b/design"] {
        let home = DesignHome::at(RepoDir::named(home).expect("a directory"));
        let under = |step: &str| format!("{}/{step}", home.dir().path_text());
        let own = Some(Refusing::OwnDesign);
        for dir in [
            home.dir().clone(),
            RepoDir::named(&under("x")).expect("a directory"),
        ] {
            for ephemeral in [false, true] {
                let code = DeliverablePlace::CodeFolder(&dir);
                assert_eq!(KeptFolder::refuses(code, ephemeral, &home), own);
                let plain = DeliverablePlace::PlainFolder(&dir);
                assert_eq!(KeptFolder::refuses(plain, ephemeral, &home), own);
            }
        }
        let page: RepoPath = under("guide.md").parse().expect("a path");
        let file = DeliverablePlace::File(&page);
        assert_eq!(KeptFolder::refuses(file, false, &home), own);
        let top = RepoDir::named("design").expect("a directory");
        assert_eq!(
            KeptFolder::refuses(DeliverablePlace::CodeFolder(&top), false, &home),
            Some(Refusing::Kept(KeptFolder::Design))
        );
        let beside = RepoDir::named("models").expect("a directory");
        assert_eq!(
            KeptFolder::refuses(DeliverablePlace::CodeFolder(&beside), false, &home),
            None
        );
    }
}

#[test]
fn kept_folder_of_dir_checks_design_and_shared() {
    assert_eq!(KeptFolder::of_dir(&RepoDir::TOP), None);
    assert_eq!(KeptFolder::of_dir(&RepoDir::named("src").unwrap()), None);
    assert_eq!(
        KeptFolder::of_dir(&RepoDir::named("design").unwrap()),
        Some(KeptFolder::Design)
    );
    assert_eq!(
        KeptFolder::of_dir(&RepoDir::named("design/app").unwrap()),
        Some(KeptFolder::Design)
    );
    assert_eq!(
        KeptFolder::of_dir(&RepoDir::named(".fair").unwrap()),
        Some(KeptFolder::Shared)
    );
    assert_eq!(
        KeptFolder::of_dir(&RepoDir::named(".fair/layers").unwrap()),
        Some(KeptFolder::Shared)
    );
}

/// A part's name as a store keys it: its tag's word, and a task's number after a slash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, fair_base::Variants)]
#[variants(spelled(sep = "/", what = "part"))]
enum Part {
    Tip,
    Task(u32),
}

/// A part of a change, the change's number and the part apart by a space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, fair_base::Spelled)]
#[spelled(sep = " ", what = "part of a change")]
struct PartOf {
    change: u32,
    part: Part,
}

#[test]
fn a_spelled_value_reads_back_the_text_it_shows_and_no_other() {
    let part = PartOf {
        change: 3,
        part: Part::Task(1),
    };
    assert_eq!(part.to_string(), "3 task/1");
    assert_eq!("3 task/1".parse::<PartOf>(), Ok(part));
    assert_eq!("tip".parse::<Part>(), Ok(Part::Tip));
    for refused in ["tip/1", "task", "task/x", "tap"] {
        assert!(refused.parse::<Part>().is_err(), "{refused}");
    }
    for refused in ["3", "3 tip/1", "x tip"] {
        assert!(refused.parse::<PartOf>().is_err(), "{refused}");
    }
}

/// Words by this crate, `see ` then the file `src/a⟦b⟧.rs` and the node `jobs.store` cited, with a literal `⟦` in the text.
fn cited_words() -> fair_base::CrateWords {
    let file: RepoPath = "src/a⟦b⟧.rs".parse().expect("a path");
    let node: fair_base::NodePath = "jobs.store".parse().expect("a node's path");
    fair_base::said!(
        fair_base::CitedText::new()
            .text("see ⟦ ")
            .cite(file)
            .text(" and ")
            .cite(node)
    )
}

#[test]
fn words_read_back_from_their_marked_form_with_each_reference_typed() {
    let words = cited_words();
    let marked = fair_base::MarkedWords(&words).word().to_string();
    assert_eq!(marked, "see ⟦⟦ ⟦path src/a⟦b⟧⟧.rs⟧ and ⟦node jobs.store⟧");
    let read = fair_base::CrateWords::read_marked(fair_base::this_crate!(), &marked);
    assert_eq!(read, Ok(words));
    // A mark that names no kind does not read.
    let refused = fair_base::CrateWords::read_marked(fair_base::this_crate!(), "a ⟦thing nobody⟧");
    assert!(refused.is_err(), "{refused:?}");
}

#[test]
fn words_read_plainly_set_each_reference_off_as_code() {
    assert_eq!(
        fair_base::Plainly(&cited_words()).to_string(),
        "see ⟦ `src/a⟦b⟧.rs` and `jobs.store`"
    );
}

#[test]
fn generic_parts_walks_every_type_parameter_unless_opted_out_as_version() {
    use fair_base::Parts;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct PartId(u32);

    impl Parts<PartId> for PartId {
        fn parts(&self, each: &mut dyn FnMut(PartId)) {
            each(*self);
        }
    }

    #[derive(Parts)]
    struct Pair<A, B> {
        left: A,
        right: B,
    }

    #[derive(Debug, PartialEq, Eq)]
    struct VersionTag;

    #[derive(Parts)]
    #[parts(version = V)]
    struct Versioned<T, V> {
        body: T,
        tag: V,
    }

    let pair = Pair {
        left: PartId(1),
        right: PartId(2),
    };
    assert_eq!(pair.all_parts(), vec![PartId(1), PartId(2)]);

    let versioned = Versioned {
        body: PartId(9),
        tag: VersionTag,
    };
    assert_eq!(versioned.tag, VersionTag);
    assert_eq!(versioned.all_parts(), vec![PartId(9)]);
}
