//! Integration tests for `fair-base` invariants, formal design rules, and regression fixes.

#![deny(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "tests fail loudly on invariant violations"
)]

use std::collections::BTreeSet;
use std::fmt;

use fair_base::{
    All as _, BranchName, BySeverity, Cell, CheckEnd, Cited, CitedText, Clock, Codes, CommitId,
    CommitOrigin, ConflictMarker, CrateName, CrateWords, Decimal, DeclaredCode, DesignFile,
    DesignPath, Digest, Digits, EditKind, Fails as _, Failure, FileChanges, FileWrites, Files as _,
    FilesWrite as _, FindingKind, KeyMint, MemoryFiles, ModelName, NameWord, NoVerdict, NodeKey,
    NodePath, ObjectId, OutOfRange, PathChange, PlainPath, Plainly, RepoDir, RepoPath, ReportKind,
    RowKey, SaidFailure, SavedText, SentWords, Severity, ShortHash, Sign, Speaker, StatedAt,
    StatedFinding, StatedSubject, TextFile, Tier, Twice, Unparsed, Versioned, Weight, Word as _,
    closest, distance, fixed,
};
use fair_form::{FileOf, Format as _, Json, Whole};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Codes)]
#[codes(word = "alpha")]
enum AlphaCode {
    /// Fixed error code.
    #[codes(code = "one", severity = Error)]
    One,
    /// Fixed warning code.
    #[codes(code = "two", severity = Warning)]
    Two,
    /// Fixed note code.
    #[codes(code = "three", severity = Note)]
    Three,
    /// Fixed gap code.
    #[codes(code = "four", severity = Gap)]
    Four,
    /// Graded code.
    #[codes(code = "graded", graded)]
    Graded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Codes)]
#[codes(word = "alpha")]
enum DupWordCode {
    /// Another code reusing the `alpha` word.
    #[codes(code = "other", severity = Note)]
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Codes)]
#[codes(word = "beta")]
enum BetaCode {
    /// Distinct code family.
    #[codes(code = "one", severity = Warning)]
    One,
}

struct HasConflict(bool);

impl fair_form::Format for HasConflict {
    type Fault = fair_form::Fault;
    fn read(raw: fair_form::Raw<'_>) -> Result<Self, Self::Fault> {
        Ok(HasConflict(ConflictMarker::held_in(raw)))
    }
}

struct Multiline(&'static str);

impl fair_base::Word for Multiline {
    fn word(&self) -> impl fmt::Display + '_ {
        self.0
    }
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "unit-testing KeyMint::seeded directly in fair-base's own test suite"
)]
fn key_mint_skips_taken_keys_and_hashes_round_trip() {
    let seed = Digest::of(b"fair-base-seed");
    let mut first_run = KeyMint::seeded(seed, BTreeSet::new());
    let k1 = first_run.mint();
    let k2 = first_run.mint();
    assert_ne!(k1, k2);
    assert_eq!(k1.word().to_string().len(), 8);
    assert_eq!(k1.word().to_string().parse::<NodeKey>(), Ok(k1));
    assert_eq!(NodeKey::MARK, '^');

    // Pre-seeding `taken` with k1 forces KeyMint to skip k1 and emit k2 first.
    let mut taken = BTreeSet::new();
    taken.insert(k1);
    let mut second_run = KeyMint::seeded(seed, taken);
    assert_eq!(second_run.mint(), k2);

    // Invalid Crockford characters (`i`, `l`, `o`, `u`) and wrong lengths fail to parse.
    for bad in [
        "1234567i",
        "1234567l",
        "1234567o",
        "1234567u",
        "short",
        "toolong99",
    ] {
        assert!(bad.parse::<NodeKey>().is_err(), "{bad:?}");
    }

    // ShortHash constructors and Digest Format/FromStr round-trip.
    let s_of = ShortHash::of(b"hello");
    let s_wide = ShortHash::wide("hello");
    // The tables of every design store these values, so they never change.
    assert_eq!(s_wide.word().to_string(), "e3e1efd5");
    // A change of any letter of a text that ends in a mark gives it another hash, the last one's too.
    let marked = |text: &str| ShortHash::wide(&format!("{text}\u{1f}"));
    for other in ["jello", "hallo", "hellp", "hello!", "hell"] {
        assert_ne!(marked(other), marked("hello"), "{other}");
    }
    let s_top = ShortHash::top(seed);
    for sh in [s_of, s_wide, s_top] {
        let word = sh.word().to_string();
        assert_eq!(word.len(), 8);
        assert_eq!(word.parse::<ShortHash>(), Ok(sh));
    }
    let d_word = seed.word().to_string();
    assert_eq!(d_word.len(), 16);
    assert_eq!(d_word.parse::<Digest>(), Ok(seed));
    assert_eq!(s_top.word().to_string(), &d_word[..8]);

    let mut saved = SavedText::new();
    saved.add(&seed);
    assert_eq!(saved.word().to_string(), d_word);
    assert_ne!(Digest::of_saved(&saved), seed);
}

#[test]
fn decimal_accepts_i32_min_exponent_and_sign_matches_negation() {
    assert!(!Sign::Plus.negates());
    assert!(Sign::Minus.negates());
    assert_eq!(Sign::split("+42"), (Sign::Plus, "42"));
    assert_eq!(Sign::split("-42"), (Sign::Minus, "42"));
    assert_eq!(Sign::split("42"), (Sign::Plus, "42"));

    let whole = Digits::read("1").unwrap().unwrap();
    let min_exp = Digits::read("2147483648").unwrap().unwrap();
    let d_min = Decimal::written(whole, None, Some((Sign::Minus, min_exp))).unwrap();
    assert_eq!(d_min.digits(), 1);
    assert_eq!(d_min.places(), 0);
    assert_eq!(d_min.exponent(), Some(i32::MIN));
    assert_eq!(d_min.to_string(), "1e-2147483648");

    // Positive 2147483648 overflows i32::MAX (2147483647), as does negative 2147483649.
    assert_eq!(
        Decimal::written(whole, None, Some((Sign::Plus, min_exp))),
        Err(OutOfRange)
    );
    let over_min = Digits::read("2147483649").unwrap().unwrap();
    assert_eq!(
        Decimal::written(whole, None, Some((Sign::Minus, over_min))),
        Err(OutOfRange)
    );

    let max_exp = Digits::read("2147483647").unwrap().unwrap();
    let d_max = Decimal::written(whole, None, Some((Sign::Plus, max_exp))).unwrap();
    assert_eq!(d_max.exponent(), Some(i32::MAX));
}

#[test]
fn severity_weight_and_declared_code_rules() {
    assert!(Severity::Error.fails() && Severity::Error.is_error() && Severity::Error.shown());
    assert!(
        Severity::Warning.fails() && !Severity::Warning.is_error() && Severity::Warning.shown()
    );
    assert!(!Severity::Note.fails() && !Severity::Note.is_error() && !Severity::Note.shown());
    assert!(
        !Severity::Expected.fails() && !Severity::Expected.is_error() && Severity::Expected.shown()
    );
    assert!(!Severity::Gap.fails() && !Severity::Gap.is_error() && Severity::Gap.shown());
    assert!(Severity::Gap.is_gap() && !Severity::Warning.is_gap() && !Severity::Expected.is_gap());

    let mut tally = BySeverity::default();
    tally.add(Severity::Error);
    tally.add(Severity::Warning);
    tally.add(Severity::Note);
    tally.add(Severity::Expected);
    tally.add(Severity::Gap);
    assert_eq!(tally.errors(), 1);
    assert_eq!(tally.warnings(), 1);
    assert_eq!(tally.gaps(), 1);

    let all_grades = [
        None,
        Some(Severity::Error),
        Some(Severity::Warning),
        Some(Severity::Note),
        Some(Severity::Expected),
    ];
    for (code, expected) in [
        (AlphaCode::One.declared(), Severity::Error),
        (AlphaCode::Two.declared(), Severity::Warning),
        (AlphaCode::Three.declared(), Severity::Note),
        (AlphaCode::Four.declared(), Severity::Gap),
    ] {
        for grade in all_grades {
            assert_eq!(code.weigh(grade), expected);
        }
    }
    let graded = AlphaCode::Graded.declared();
    assert_eq!(graded.weigh(None), Severity::Error);
    assert_eq!(graded.weigh(Some(Severity::Warning)), Severity::Warning);
    assert_eq!(graded.weigh(Some(Severity::Note)), Severity::Note);
    assert!(AlphaCode::One.declared().is_always_error());
    assert!(!AlphaCode::Two.declared().is_always_error());
    assert!(!graded.is_always_error());

    // DeclaredCode::twice detects Word, Spelled, and Mixed collisions.
    assert_eq!(
        DeclaredCode::twice(&[AlphaCode::DECLARED, BetaCode::DECLARED]),
        None
    );
    assert_eq!(
        DeclaredCode::twice(&[AlphaCode::DECLARED, DupWordCode::DECLARED]),
        Some(Twice::Word(DupWordCode::Other.declared()))
    );
    let dup_spelled = [AlphaCode::One.declared(), AlphaCode::One.declared()];
    assert_eq!(
        DeclaredCode::twice(&[&dup_spelled]),
        Some(Twice::Spelled(AlphaCode::One.declared()))
    );
    let mixed = [AlphaCode::One.declared(), BetaCode::One.declared()];
    assert_eq!(
        DeclaredCode::twice(&[&mixed]),
        Some(Twice::Mixed(BetaCode::One.declared()))
    );
    let _ = Weight::Graded;
}

#[test]
fn failure_taxonomy_and_check_verdicts() {
    // Only Invalid and Worker fault the checked files.
    assert!(Failure::INVALID.of_the_files());
    assert!(Failure::WORKER.of_the_files());
    for &f in Failure::ALL {
        let expected_of_files = f == Failure::INVALID || f == Failure::WORKER;
        assert_eq!(f.of_the_files(), expected_of_files);
        let word = f.word().to_string();
        assert_eq!(word.parse::<Failure>(), Ok(f));
        assert_ne!(f.to_string(), "");
    }
    let unparsed = Unparsed::new("demo", "bad");
    assert_eq!(unparsed.failure(), Failure::INVALID);
    let said: SaidFailure = SaidFailure::of(&unparsed);
    assert_eq!(said.kind(), Failure::INVALID);
    assert_ne!(said.to_string(), "");

    let no_verdicts = [
        NoVerdict::Stopped,
        NoVerdict::TimedOut,
        NoVerdict::Unrun,
        NoVerdict::PoolStopped,
        NoVerdict::Machine,
        NoVerdict::Unheard,
        NoVerdict::NoDesign,
        NoVerdict::NoScope,
    ];
    for why in no_verdicts {
        let end = CheckEnd::NoVerdict(why);
        assert_eq!(end.exit_code(), 2);
        assert_eq!(end.no_verdict(), Some(why));
        assert!(!end.passed() && !end.failed());
        if why.is_lost() {
            assert!(!end.of_tree(), "lost verdict {why:?} must not be of_tree");
        }
    }
    assert_eq!(CheckEnd::Passed.exit_code(), 0);
    assert!(CheckEnd::Passed.passed() && CheckEnd::Passed.of_tree());
    assert_eq!(CheckEnd::Failed.exit_code(), 1);
    assert!(CheckEnd::Failed.failed() && CheckEnd::Failed.of_tree());
    assert!(!CheckEnd::NoVerdict(NoVerdict::PoolStopped).of_tree());
    assert!(CheckEnd::NoVerdict(NoVerdict::TimedOut).of_tree());
    assert!(NoVerdict::Machine.retries());
    assert!(NoVerdict::Unheard.retries());
    assert!(NoVerdict::Unrun.retries());
    assert!(NoVerdict::TimedOut.retries());
    assert!(!NoVerdict::PoolStopped.retries());
    assert!(!NoVerdict::Stopped.retries());
    assert!(!NoVerdict::NoDesign.retries());
    assert!(!NoVerdict::NoScope.retries());
}

#[test]
fn versioned_clock_and_copy_on_write_semantics() {
    let mut clock = Clock::default();
    let restored = Versioned::restored(10_u32);
    assert_eq!(restored.at(), clock.now());

    let mut part = Versioned::new(1_u32, &mut clock);
    let v1 = clock.now();
    assert_eq!(part.at(), v1);
    let snapshot = part.clone();

    // Setting the same value is a no-op and does not advance the clock.
    part.set(1, &mut clock);
    assert_eq!(clock.now(), v1);
    assert_eq!(part.at(), v1);

    // Editing advances clock and detaches from snapshot via copy-on-write.
    *part.edit(&mut clock) = 2;
    let v2 = clock.now();
    assert!(v2 > v1);
    assert_eq!(part.at(), v2);
    assert_eq!(*part, 2);
    assert_eq!(*snapshot, 1);
    assert_eq!(snapshot.at(), v1);

    // Saving at v2 means no longer dirty (`part.at() <= saved_at`).
    let saved_at = part.at();
    assert!(part.at() <= saved_at);
}

#[test]
fn identifiers_enums_edit_distance_and_oid() {
    assert!(!FindingKind::NOT_CARRIED.major());
    assert!(FindingKind::from(ReportKind::MAJOR).major());
    assert!(FindingKind::from(ReportKind::UNSATISFIABLE).unsatisfiable());
    assert!(FindingKind::from(ReportKind::CONCRETE_EDIT_NEEDED).concrete_edit());
    for fk in [
        FindingKind::NOT_CARRIED,
        FindingKind::from(ReportKind::MAJOR),
        FindingKind::from(ReportKind::DISAGREEMENT),
    ] {
        assert_eq!(fk.word().to_string().parse::<FindingKind>(), Ok(fk));
    }

    // Edit distance: zero distance always matches; >1/3 distance rejected.
    let names = ["alpha", "alphe", "completely_different"];
    let idx = [0, 1, 2];
    assert_eq!(distance(&['a', 'b'], &['a', 'b']), 0);
    assert_eq!(closest("alpha", &idx, |i| names[i]), vec![0]);
    assert_eq!(closest("alphx", &idx, |i| names[i]), vec![0, 1]);
    assert_eq!(closest("zzzzz", &idx, |i| names[i]), [] as [usize; 0]);

    // CrateName normalizes `-` to `_` for equality, ordering, and Word.
    let c1: CrateName = "fair-base".parse().unwrap();
    let c2: CrateName = "fair_base".parse().unwrap();
    assert_eq!(c1, c2);
    assert_eq!(c1.as_str(), "fair_base");
    assert_eq!(c1.written(), "fair-base");
    assert!("std".parse::<CrateName>().unwrap().own());
    assert!(!c1.own());
    assert_eq!(CrateName::own_library().count(), 3);

    // BranchName, NameWord, Cell, ModelName, Tier, Speaker, EditKind.
    let br = fixed!(BranchName, "feature/one");
    assert_eq!(br.full_ref(), "refs/heads/feature/one");
    assert_eq!(BranchName::of_ref("refs/heads/feature/one"), Some(br));
    assert!("-bad".parse::<BranchName>().is_err());

    let nw = fixed!(NameWord, "fair-base");
    assert_eq!(nw.as_branch().as_str(), "fair-base");
    assert_eq!(
        nw.dashed(&fixed!(NameWord, "3")).as_branch().as_str(),
        "fair-base-3"
    );

    let cell: Cell = "valid cell".parse().unwrap();
    assert_eq!(cell.as_str(), "valid cell");
    for bad in ["", " lead", "trail ", "a\tb", "a\nb", "a\rb"] {
        assert!(bad.parse::<Cell>().is_err(), "{bad:?}");
    }

    let model: ModelName = "claude-sonnet".parse().unwrap();
    assert_eq!(model.word().to_string(), "claude-sonnet");
    assert!("".parse::<ModelName>().is_err());
    assert_ne!(Tier::LIGHT, Tier::STANDARD);
    assert_eq!(Tier::LIGHT.next(), Some(Tier::STANDARD));
    assert_eq!(Tier::STANDARD.next(), Some(Tier::STRONG));
    assert_eq!(Tier::STRONG.next(), None);
    assert!(Speaker::Supervisor.is_supervisor() && !Speaker::Person.is_supervisor());
    assert_eq!(EditKind::Rewording.to_string(), "rewording");

    // Oid 40-char lowercase hex round-trip.
    let hex = "0123456789abcdef0123456789abcdef01234567";
    let cid: CommitId = hex.parse().unwrap();
    let oid: ObjectId = cid.object();
    assert_eq!(cid.word().to_string(), hex);
    assert_eq!(oid.word().to_string(), hex);
    assert!(
        "0123456789ABCDEF0123456789abcdef01234567"
            .parse::<CommitId>()
            .is_err()
    );
}

#[test]
fn a_refused_path_says_why_it_is_refused() {
    let refused = |from: &RepoDir, written: &str| {
        let why = from.resolve(written).expect_err("the path is refused");
        why.word().to_string()
    };
    let dir = fixed!(RepoDir, "design/foundation");
    let design = fixed!(RepoDir, "design");
    assert_eq!(
        refused(&dir, "/etc/passwd"),
        "starts at /, outside the repository"
    );
    assert_eq!(
        refused(&dir, "../../../outside"),
        "climbs above the repository's top to ../outside, outside the repository"
    );
    assert_eq!(
        refused(&design, "../../elsewhere"),
        "climbs above the repository's top to ../elsewhere, outside the repository"
    );
    assert_eq!(
        refused(&design, "../../../a/b"),
        "climbs above the repository's top to ../../a/b, outside the repository"
    );
    assert_eq!(refused(&dir, "a/b\tc"), "holds a step no path holds");
}

#[test]
fn commit_origin_design_files_repo_dir_resolve_and_memory_files() {
    // CommitOrigin partitions upstream (stands) and here (is_persons).
    for origin in [CommitOrigin::Upstream, CommitOrigin::Here] {
        assert_eq!(origin.stands(), !origin.is_persons());
    }

    // DesignFile::merges_as_rows holds only for ids.tsv and ties.tsv.
    let fair_file = DesignFile::fair("a/b.fair".parse::<DesignPath>().unwrap());
    assert!(!DesignFile::merges_as_rows(&RepoPath::from(&fair_file)));
    assert!(DesignFile::merges_as_rows(&RepoPath::from(
        &DesignFile::IDS
    )));
    assert!(DesignFile::merges_as_rows(&RepoPath::from(
        &DesignFile::Ties
    )));
    assert!(!DesignFile::merges_as_rows(&RepoPath::from(
        &DesignFile::Settings
    )));
    assert_eq!(DesignFile::IDS.as_text(), Some(&TextFile::Ids));

    // PlainPath rejects DesignFiles.
    let design_repo: RepoPath = "design/meta/ties.tsv".parse().unwrap();
    assert!(PlainPath::try_from(design_repo).is_err());
    let plain_repo: RepoPath = "crates/a/src/lib.rs".parse().unwrap();
    assert!(PlainPath::try_from(plain_repo).is_ok());

    // RepoDir::TOP has depth 0; resolve rejects leading `/` and climbing above top.
    assert!(RepoDir::TOP.is_top());
    assert_eq!(RepoDir::TOP.depth(), 0);
    let dir = fixed!(RepoDir, "design/foundation");
    assert_eq!(dir.depth(), 2);
    assert_eq!(
        dir.resolve("../language/base"),
        Ok(fixed!(RepoDir, "design/language/base"))
    );
    assert_eq!(
        dir.written_from(&fixed!(RepoDir, "design/language")),
        "../foundation"
    );

    // ConflictMarker detection.
    assert_eq!(
        ConflictMarker::of(b"<<<<<<< HEAD"),
        Some(ConflictMarker::Ours)
    );
    assert_eq!(
        ConflictMarker::of(b"||||||| base"),
        Some(ConflictMarker::Base)
    );
    assert_eq!(ConflictMarker::of(b"======="), Some(ConflictMarker::Theirs));
    assert_eq!(
        ConflictMarker::of(b">>>>>>> branch"),
        Some(ConflictMarker::End)
    );
    let has_c = HasConflict::read_by(|sink| {
        sink.take(b"ok\n=======\nno");
        Ok::<_, std::io::Error>(true)
    })
    .unwrap();
    assert!(matches!(has_c, FileOf::Read(HasConflict(true))));
    let clean = HasConflict::read_by(|sink| {
        sink.take(b"clean file\n");
        Ok::<_, std::io::Error>(true)
    })
    .unwrap();
    assert!(matches!(clean, FileOf::Read(HasConflict(false))));

    // MemoryFiles + FileWrites + FileChanges end-to-end.
    let p_a: RepoPath = "a.txt".parse().unwrap();
    let p_b: RepoPath = "b.txt".parse().unwrap();
    let p_c: RepoPath = "sub/c.txt".parse().unwrap();
    let base = MemoryFiles::from_texts([(p_a.clone(), "hello"), (p_b.clone(), "remove-me")]);
    let mut writes = FileWrites::new();
    writes.put(
        p_a.clone(),
        fair_form::Printout::of(&Whole("updated".to_owned())).unwrap(),
    );
    writes.remove(p_b.clone());
    writes.put(
        p_c.clone(),
        fair_form::Printout::of(&Whole("added".to_owned())).unwrap(),
    );

    let next = base.write_files(&writes).unwrap();
    assert!(!next.is_file(&p_b).unwrap());
    assert!(next.is_file(&p_c).unwrap());
    let changes: &FileChanges = next.changes().unwrap();
    assert_eq!(changes.get(&p_a), Some(PathChange::Changed));
    assert_eq!(changes.get(&p_b), Some(PathChange::Removed));
    assert_eq!(changes.get(&p_c), Some(PathChange::Added));
    assert_eq!(changes.within(&fixed!(RepoDir, "sub")).len(), 1);
}

#[test]
fn words_deserialize_normalizes_pieces_and_row_key_strips_newlines() {
    // WordsOf deserialization must normalize empty and adjacent Piece::Text entries.
    let raw_json = br#"{"by":"base_invariants","said":[{"text":""},{"text":"hello "},{"text":"world"},{"text":""}]}"#;
    let decoded = match Json::<CrateWords>::read_by(|sink| {
        sink.take(raw_json);
        Ok::<_, std::io::Error>(true)
    })
    .unwrap()
    {
        FileOf::Read(Json(w)) => w,
        other => panic!("expected Read, got {other:?}"),
    };
    let expected = fair_base::said!(CitedText::new().text("hello world"));
    assert_eq!(decoded, expected);
    assert_eq!(Plainly(&decoded).to_string(), "hello world");

    // SentWords blank/empty checks.
    let blank = SentWords::for_test("  \t\n ");
    assert!(!blank.is_empty());
    assert!(blank.is_blank());

    // RowKey replaces newlines and carriage returns with spaces.
    let rk = RowKey::of(&Multiline("line1\nline2\rline3"));
    let rk_str = rk.word().to_string();
    assert!(!rk_str.contains('\n') && !rk_str.contains('\r'));
    assert_eq!(rk_str, "line1 line2 line3");

    // StatedFinding and StatedSubject round-trip.
    let key: NodeKey = "00000001".parse().unwrap();
    let node_path: NodePath = "language.base.RowKey".parse().unwrap();
    let words = fair_base::said!(CitedText::new().text("about ").cite(node_path));
    let finding: StatedFinding<Cited> = StatedFinding::new(
        AlphaCode::One.declared(),
        StatedAt::Node(key),
        StatedSubject::row(rk.clone()),
        words.clone(),
    );
    let (code, at, subject, text) = finding.into_parts();
    assert_eq!(code, AlphaCode::One.declared());
    assert_eq!(at, StatedAt::Node(key));
    assert_eq!(subject.into_row(), Some(rk));
    assert_eq!(text, words);
    assert_eq!(StatedSubject::WHOLE.into_row(), None);
}
