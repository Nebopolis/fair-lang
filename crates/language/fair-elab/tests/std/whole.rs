//! That elaboration leaves out nothing a design says.
//!
//! Each piece of a design is changed on its own, by what the grammar lets
//! stand in its place. Where the changed design still holds no error, what
//! elaboration gives of it must differ, or it left the piece out.

#![expect(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use fair_base::Severity;
use fair_form::Whole;
use fair_lang_base::{FileId, Span};
use fair_os::Disk;
use fair_syntax::{Instead, PieceRead};

use crate::common::{design, language, std};

/// What elaboration leaves out.
const LEFT_OUT: [&str; 8] = [
    // ML-6486: no stage after the names reads what undoes an effect.
    "FRAME: [\"undo\" QNAME] after \"writes\", left out",
    "FRAME: QNAME after \"undo\", replaced",
    "effect: [\"undo\" QNAME] after \"writes\", left out",
    "effect: QNAME after \"undo\", replaced",
    // `by check` is what a rule without it is held by.
    "rule: [\"by\" NAME] after \"may\", left out",
    // Each is found by its name.
    "ITEMS: {ABOVE} ITEM [BESIDE] {\",\" {ABOVE} ITEM [BESIDE]} after \"{\" again, in another order",
    "subset: NAME {\"|\" NAME} after \"=\" again, in another order",
    "use: NAME {\",\" NAME} after \"{\" again, in another order",
];

/// The parts that no change of a design shows to be read.
const UNSEEN: [&str; 13] = [
    // Only std says what it is given.
    "part: given",
    "given: NAME after \"given\"",
    "FIELD: [given] after \"=\"",
    "FIELD: given after \"=\"",
    // No attribute stands on a type or a subset.
    "type: part",
    "subset: \"subset\" NAME \"=\" NAME {\"|\" NAME} NL {part}",
    "subset: \"subset\" NAME \"=\" NAME {\"|\" NAME} NL {part} again",
    "subset: part",
    // It is `check` in each rule.
    "rule: NAME after \"by\"",
    // It is `this` in each op.
    "op: QNAME after \"reads\"",
    // No other word or mark there takes what it takes.
    "BINDER: \"sum\"",
    "ADD: \"++\"",
    "MUL: \"∩\"",
];

/// What takes a file, dir or log to say which one it is, and reads nothing
/// that a step changes.
const WHICH_ONE: [&str; 2] = ["store.path_of", "store.write"];

/// What reads something that a step changes of a file, dir or log, and is
/// read as if no step could change it (ML-7917).
const READ_AS_FIXED: [&str; 8] = [
    "store.content",
    "store.entries",
    "store.kind",
    "store.logged",
    "store.modified",
    "store.read",
    "store.size",
    "store.written",
];

/// A name no design writes.
const FRESH: &str = "a_name_no_design_writes";

/// How many of the pieces that one part reads are changed until one is read.
const TRIED: usize = 40;

/// A design that holds no error, which the pieces are taken of.
struct Sound {
    name: String,
    /// Its files, each by its path under the top folder.
    files: Vec<(String, String)>,
    /// What elaboration gives of it.
    given: String,
    /// The names it writes.
    names: BTreeSet<String>,
}

/// A piece of a design's file.
struct Piece<'d> {
    design: &'d Sound,
    file: usize,
    read: PieceRead,
}

/// What the changes of a piece show.
enum Verdict {
    /// One gives something else.
    Read,
    /// Each that leaves no error gives the same. This is one.
    LeftOut(String),
    /// Each leaves an error, or writes the same text. This is one.
    Unseen(String),
}

/// The names each part reads, by the place of the part.
type Kin = BTreeMap<usize, BTreeSet<String>>;

/// The design files under `root`, each by its path from there.
fn files(root: &Path) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for at in Disk::files_under(root, |_| false).expect("a design reads") {
        if at.extension().is_none_or(|end| end != "fair") {
            continue;
        }
        let read = Disk::read::<Whole>(&at).expect("a design's file reads");
        let Some(Whole(text)) = read.present().expect("a design's file is text") else {
            panic!("{} is there", at.display());
        };
        let path = at.strip_prefix(root).expect("a file under its design");
        files.push((path.display().to_string(), text));
    }
    files.sort();
    files
}

/// The designs of these tests, which write each form of the language.
fn designs() -> Vec<Sound> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/whole");
    let listed = Disk::list(&folder).expect("the designs read");
    let mut designs = Vec::new();
    for one in listed.expect("the designs are there") {
        let name = one.path().file_name().expect("a design has a name");
        let name = name.display().to_string();
        let files = files(one.path());
        designs.push(Sound {
            given: given(&files).unwrap_or_else(|errors| panic!("{name}: {errors:#?}")),
            names: files.iter().flat_map(|(_, text)| names(text)).collect(),
            name,
            files,
        });
    }
    designs.sort_by(|one, other| one.name.cmp(&other.name));
    designs
}

/// What elaboration gives of `files`.
///
/// # Errors
/// The errors the design holds, each after the line it is on.
fn given(files: &[(String, String)]) -> Result<String, Vec<String>> {
    let texts: BTreeMap<&str, &str> = (files.iter())
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let files: Vec<(&str, &str)> = texts.iter().map(|(path, text)| (*path, *text)).collect();
    let read = design(std(), &files);
    let errors: Vec<String> = (read.diags().into_iter())
        .filter(|diag| diag.severity() == Severity::Error)
        .map(|diag| {
            let at = diag.at();
            let path = read.path(at.file()).map_or("", String::as_str);
            let (before, _, _) = split(texts.get(path).unwrap_or(&""), at);
            format!("{path}:{}: {}", before.lines().count().max(1), diag.what())
        })
        .collect();
    if errors.is_empty() {
        Ok(read.modelled().elaborated_shown())
    } else {
        Err(errors)
    }
}

/// The one text of `text`, none where it does not read.
fn written(text: &str) -> Option<String> {
    let read = language().read(FileId::of_design(0), text);
    language().write(&read).ok()
}

/// Each name that `text` writes.
fn names(text: &str) -> impl Iterator<Item = String> {
    let read = language().read(FileId::of_design(0), text);
    (read.names_spelled(text).into_iter()).map(|(_, name)| name.as_str().to_owned())
}

/// What stands in `text` before the bytes `at`, in them and after them.
fn split(text: &str, at: Span) -> (&str, &str, &str) {
    let (before, rest) = text.split_at(at.start() as usize);
    let (piece, after) = rest.split_at((at.end() - at.start()) as usize);
    (before, piece, after)
}

/// The pieces of `designs`, each design's in order.
fn pieces(designs: &[Sound]) -> impl Iterator<Item = Piece<'_>> {
    designs.iter().flat_map(|design| {
        let files = design.files.iter().enumerate();
        files.flat_map(move |(file, (path, text))| {
            let read = language().pieces_read(FileId::of_design(0), text);
            let read = read.unwrap_or_else(|| panic!("{}/{path} reads", design.name));
            (read.into_iter()).map(move |read| Piece { design, file, read })
        })
    })
}

impl Piece<'_> {
    /// What a change does to the piece.
    fn change(&self) -> &'static str {
        match self.read.instead {
            Instead::Nothing => "left out",
            Instead::Turned(..) => "in another order",
            Instead::One(_)
            | Instead::Name
            | Instead::Number
            | Instead::Quantity
            | Instead::Text => "replaced",
        }
    }

    /// The part that reads the piece.
    fn part(&self) -> usize {
        *self.read.parts.last().expect("a part reads each piece")
    }

    fn text(&self) -> &str {
        &self.design.files[self.file].1
    }

    fn was(&self) -> &str {
        split(self.text(), self.read.at).1
    }

    /// What may stand for the piece, by the grammar: of names, those that
    /// the same part reads elsewhere and one that no design writes.
    fn others(&self, kin: &Kin) -> Vec<String> {
        let was = self.was();
        let mut all = match &self.read.instead {
            Instead::Nothing => vec![String::new()],
            Instead::One(words) => words.iter().map(|word| (*word).to_owned()).collect(),
            Instead::Name => {
                let kin = kin.get(&self.part()).into_iter().flatten();
                let kin = kin.filter(|name| self.design.names.contains(*name));
                kin.cloned().chain([FRESH.to_owned()]).collect()
            }
            Instead::Number => vec!["0".into(), "1".into(), "2".into(), format!("1{was}")],
            Instead::Quantity => vec![format!("1{was}")],
            Instead::Text => vec![format!("\"x{}", was.trim_start_matches('"'))],
            Instead::Turned(one, other) => {
                let between = Span::between(one.file(), one.end(), other.start());
                let [other, between, one] =
                    [*other, between, *one].map(|at| split(self.text(), at).1);
                vec![format!("{other}{between}{one}")]
            }
        };
        all.retain(|other| other != was);
        all
    }

    /// What elaboration gives of the design with `other` for the piece. None
    /// where it writes the same text.
    fn given_with(&self, other: &str) -> Option<Result<String, Vec<String>>> {
        let (before, _, mut after) = split(self.text(), self.read.at);
        let indent = before.trim_end_matches(' ');
        if other.is_empty() && (indent.is_empty() || indent.ends_with('\n')) {
            // What is left of the line starts at its indent.
            after = after.trim_start_matches(' ');
        }
        let new = format!("{before}{other}{after}");
        let text = written(&new)?;
        if Some(text) == written(self.text()) {
            return None;
        }
        let mut files = self.design.files.clone();
        files[self.file].1 = new;
        Some(given(&files))
    }

    /// The line of the piece, with `other` beside it.
    fn shown(&self, other: &str) -> String {
        let (before, was, after) = split(self.text(), self.read.at);
        let before = before.lines().last().unwrap_or_default().trim_start();
        let after = after.lines().next().unwrap_or_default();
        let (name, was) = (&self.design.name, was.replace('\n', "⏎"));
        format!("{name}: {before}⟦{was} → {other}⟧{after}")
    }

    fn verdict(&self, kin: &Kin) -> Verdict {
        let mut verdict = Verdict::Unseen(self.shown("nothing else"));
        for other in self.others(kin) {
            match self.given_with(&other) {
                None => {}
                Some(Ok(given)) if given != self.design.given => return Verdict::Read,
                Some(Ok(_)) => verdict = Verdict::LeftOut(self.shown(&other)),
                Some(Err(errors)) => {
                    if let Verdict::Unseen(how) = &mut verdict {
                        *how = format!("{}, {}", self.shown(&other), errors.join(", "));
                    }
                }
            }
        }
        verdict
    }
}

/// `of` each of `all`, several at once.
fn each<T: Sync, R: Send>(all: &[T], of: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let found = Mutex::new(BTreeMap::new());
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let nth = next.fetch_add(1, Ordering::Relaxed);
                    let Some(one) = all.get(nth) else { break };
                    let is = of(one);
                    found.lock().expect("no worker fails").insert(nth, is);
                }
            });
        }
    });
    let found = found.into_inner().expect("no worker fails");
    found.into_values().collect()
}

/// Fails where `found` is not what `listed` says. Each found comes with how
/// it was.
fn is_listed(what: &str, found: &BTreeMap<String, String>, listed: &[&str]) {
    let new = found
        .iter()
        .filter(|(one, _)| !listed.contains(&one.as_str()));
    let new: Vec<String> = new
        .map(|(one, how)| format!("\n  {one}\n    {how}"))
        .collect();
    let gone: Vec<&&str> = listed
        .iter()
        .filter(|one| !found.contains_key(**one))
        .collect();
    assert!(
        new.is_empty() && gone.is_empty(),
        "{what}, and not listed:{}\nlisted, and not so: {gone:#?}",
        new.concat()
    );
}

#[test]
fn elaboration_leaves_out_nothing_that_a_design_says() {
    let parts = language().grammar_parts();
    let designs = designs();
    // A part is read in its own way by what stands around it, so each is
    // asked by itself in the two parts around it.
    let mut asked: BTreeMap<(Vec<usize>, &str), Vec<Piece<'_>>> = BTreeMap::new();
    let mut kin = Kin::new();
    for piece in pieces(&designs) {
        let around = piece.read.parts.len().saturating_sub(3);
        let key = (piece.read.parts[around..].to_vec(), piece.change());
        if piece.read.instead == Instead::Name {
            (kin.entry(piece.part()).or_default()).insert(piece.was().to_owned());
        }
        asked.entry(key).or_default().push(piece);
    }
    let asked: Vec<_> = asked.into_iter().collect();
    let shown = each(&asked, |(_, pieces)| {
        let mut shown = None;
        for piece in pieces.iter().take(TRIED) {
            match (piece.verdict(&kin), &shown) {
                (Verdict::Read, _) => return Verdict::Read,
                (Verdict::Unseen(_), Some(_))
                | (Verdict::LeftOut(_), Some(Verdict::LeftOut(_))) => {}
                (verdict, _) => shown = Some(verdict),
            }
        }
        shown.expect("a part asked has a piece")
    });
    let (mut read, mut left_out) = (BTreeSet::new(), BTreeMap::new());
    let mut unseen: BTreeMap<usize, String> = BTreeMap::new();
    for (((around, change), pieces), shown) in asked.iter().zip(shown) {
        // A qualified name is told by what it stands in.
        let mut inner = around.iter().rev();
        let part = inner
            .find(|part| parts[**part] != "QNAME: NAME")
            .expect("a part");
        match shown {
            Verdict::Read => {
                read.extend(
                    pieces
                        .iter()
                        .flat_map(|piece| piece.read.parts.iter().copied()),
                );
            }
            Verdict::LeftOut(how) => {
                read.insert(*part);
                left_out.insert(format!("{}, {change}", parts[*part]), how);
            }
            Verdict::Unseen(how) => {
                unseen.insert(*part, how);
            }
        }
    }
    is_listed("elaboration leaves out", &left_out, &LEFT_OUT);
    let unread = parts.iter().enumerate().filter(|(nth, part)| {
        // A keyword is a name there as any other is.
        !read.contains(nth) && !part.starts_with("KEYWORD: ")
    });
    let unseen = unread.map(|(nth, part)| {
        let how = unseen.remove(&nth);
        (
            part.clone(),
            how.unwrap_or_else(|| "no design writes it".to_owned()),
        )
    });
    is_listed(
        "no change shows that it is read",
        &unseen.collect(),
        &UNSEEN,
    );
}

#[test]
fn what_a_step_may_change_is_read_as_such() {
    // A name that may be primed is one that a step changes, so without the
    // prime it has to be read as a place too.
    let places = |given: &str| given.matches("Held(").count();
    let mut fixed = BTreeMap::new();
    for design in designs() {
        let all = pieces(std::slice::from_ref(&design));
        let names = all.filter(|piece| piece.read.instead == Instead::Name);
        let names: Vec<Piece<'_>> = names.collect();
        let found = each(&names, |name| {
            let primed = format!("{}'", name.was());
            let given = name.given_with(&primed)?.ok()?;
            let (before, _, _) = split(name.text(), name.read.at);
            let reader = before.trim_end_matches('(').rsplit([' ', '(']).next()?;
            (places(&given) != places(&design.given))
                .then(|| (reader.to_owned(), name.shown(&primed)))
        });
        fixed.extend(found.into_iter().flatten());
    }
    let listed = [&WHICH_ONE[..], &READ_AS_FIXED[..]].concat();
    is_listed("it reads what a step changes as fixed", &fixed, &listed);
}
