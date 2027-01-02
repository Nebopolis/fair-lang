//! A whole design file at the boundary of the language: text in, a tree
//! of typed nodes, the one text out.

use std::collections::BTreeSet;

use fair_base::{FolderPath, Name};
use fair_lang_base::{Diags, FileId, Id};

use crate::forms::seal::Named as _;
use crate::forms::{DeclIs, Marked, TopLine};
use crate::tree::Holds;
use crate::{
    Decl, Draft, Error, File, Language, Line, Member, NodeRef, PutAt, Slot, Spot, Top, TopRun,
};

fn language() -> Language {
    Language::new()
}

fn read(text: &str) -> File {
    language().read(FileId::of_design(0), text)
}

/// The errors of `file`, each as the line of `text` it is at and its text.
fn errors(file: &File, text: &str) -> Vec<(usize, String)> {
    let line = |at: u32| text[..at as usize].matches('\n').count() + 1;
    Diags::of(file)
        .into_iter()
        .map(|diag| (line(diag.at().start()), diag.what().to_string()))
        .collect()
}

/// `GRAMMAR.txt` is written by `cargo run -p fair-syntax --example file --
/// --grammar fair-syntax/GRAMMAR.txt`, run in `crates/language`.
#[test]
fn the_reference_is_the_text_of_the_grammar_that_reads() {
    assert_eq!(language().reference(), include_str!("../../GRAMMAR.txt"));
}

const FORMS: &str = include_str!("forms.fair");

#[test]
fn a_file_of_every_form_reads_and_is_written_back_to_the_same_bytes() {
    let file = read(FORMS);
    assert_eq!(errors(&file, FORMS), []);
    assert_eq!(language().write(&file).as_deref(), Ok(FORMS));

    // A section's members are the lines from its own to the next.
    let sections = file.sections();
    let members: Vec<_> = sections.iter().map(|s| s.members.len()).collect();
    assert_eq!(members, [3, 16, 10, 4, 5, 16]);
    assert!(sections[0].head.is_none() && sections[1].head.is_some_and(|s| s.vis.is_some()));

    // A node is named across files by its arena and its id, and a member
    // is a node of another arena than a name.
    let Ok(Top(TopLine::Decl(Marked {
        decl: Decl(DeclIs::Record(job)),
        ..
    }))) = file.tree().lines()[10].is()
    else {
        panic!("{:?}", file.tree().lines()[10]);
    };
    let node = file.node(*job);
    assert_eq!(
        (node.file, node.slot),
        (FileId::of_design(0), Slot::from(*job))
    );
    let store = file.tree().store();
    let Ok(head) = &Holds::nodes(store).get(*job).head else {
        panic!("{node:?}");
    };
    let fields = head.slots.fields().map(|field| field.name);
    let names: Vec<_> = fields
        .map(|id| Holds::<Member>::nodes(store).get(id).name().as_str())
        .collect();
    assert_eq!(names, ["key", "state", "result", "note", "type", "for"]);
}

#[test]
fn text_that_is_not_in_its_one_form_is_written_in_it() {
    let loose = "\
#fair


pub  record job[ T ]{...pool,`type`:TYPE[T],`etc`:int=(1)via unique,etc}  # c
    # under
  via  attr{on={`record`}}
  via bare { }
fn f(a:int)->int=a
record  pair {
     a: int,

  b: int
} where a < b   # ordered
  via unique
enum few =
  | one
  | two
enum kept =
  | one # the first
  | two
";
    let loose = loose.replace("->", "→");
    let one = "\
# fair

pub record job[T] { ...pool, type: TYPE[T], `etc`: int = 1 via unique, etc } # c
  # under
  via attr { on = { `record` } }
  via bare
fn f(a: int) → int = a
record pair { a: int, b: int } where a < b # ordered
  via unique
enum few = one | two
enum kept =
  | one # the first
  | two
";
    let written = language().write(&read(&loose));
    assert_eq!(written.as_deref(), Ok(one));
    assert_eq!(language().write(&read(one)).as_deref(), Ok(one));
}

#[test]
fn a_long_line_breaks_at_its_rows_and_a_comment_keeps_its_item() {
    // A field and an item of a value hold their comments, which break the
    // bracket. A row that is too long stands between parentheses the
    // reader drops, a part to a line where one line does not hold it, and
    // parentheses a short row does not need are not written. A bracket
    // breaks at the marks of its own list only, and a quantifier is a row
    // of its members, its filter and its body.
    let loose = "\
# fair
record noted { a: int, # the first
    # before the second
  b: list[int] }
file state { path = \"state.json\" # where it is kept
}
rule joined must when (ready ∧
    idle) then (done)
rule parted for job_lifecycle must when started ∧ claim = unstarted ∧ lock_free ∧ (waiting ∨ parked) then ¬ resumed
fn pick(x: int) → int = match x | 1 → the_first_of_the_values | 2 → the_second_of_the_values | else → the_rest_of_the_values
const chosen: int = pick(match the_value_matched | 1 → the_first_of_the_values | 2, 3 → the_second_of_the_values | else → the_rest)
rule kept must then ∀ f, g ∈ file where f.written = fresh ∧ g.kept_for_the_whole_run · written(f) ⇒ ¬ write(f) ∧ ¬ remove(g)
";
    let one = "\
# fair
record noted {
  a: int, # the first
  # before the second
  b: list[int]
}
file state {
  path = \"state.json\" # where it is kept
}
rule joined must when ready ∧ idle then done
rule parted for job_lifecycle must when (
  started ∧ claim = unstarted ∧ lock_free ∧ (waiting ∨ parked)
) then ¬ resumed
fn pick(x: int) → int = (
  match x
  | 1 → the_first_of_the_values
  | 2 → the_second_of_the_values
  | else → the_rest_of_the_values
)
const chosen: int = pick(
  match the_value_matched
  | 1 → the_first_of_the_values
  | 2, 3 → the_second_of_the_values
  | else → the_rest
)
rule kept must then (
  ∀ f, g ∈ file
  where f.written = fresh ∧ g.kept_for_the_whole_run
  · written(f) ⇒ ¬ write(f) ∧ ¬ remove(g)
)
";
    let file = read(loose);
    assert_eq!(errors(&file, loose), []);
    assert_eq!(language().write(&file).as_deref(), Ok(one));
    assert_eq!(language().write(&read(one)).as_deref(), Ok(one));
}

#[test]
fn an_enum_is_one_list_of_variants_however_it_is_laid_out() {
    // The two layouts read as the same nodes in the same shape, which
    // differ only by the bytes they came from.
    let layouts = [
        "# fair\nenum few = one | two\n",
        "# fair\nenum few =\n  | one\n  | two\n",
    ];
    let variants = layouts.map(|text| {
        let file = read(text);
        let Ok(Top(TopLine::Decl(Marked {
            decl: Decl(DeclIs::Enum(id)),
            ..
        }))) = file.tree().lines()[0].is()
        else {
            panic!("{file:?}");
        };
        let decl = Holds::nodes(file.tree().store()).get(*id);
        let crate::tree::Listing::Items(_, lines) = &decl.head else {
            panic!("{decl:?}");
        };
        assert!(
            lines
                .iter()
                .all(|line| line.comment().is_none() && line.before().is_empty())
        );
        decl.variants()
            .map(|variant| variant.name)
            .collect::<Vec<Id<Name>>>()
    });
    assert_eq!(variants[0], variants[1]);
    assert_eq!(variants[0].len(), 2);
}

const FAULTS: &str = "\
# fair
use std.proto
  via unique
record job { key: job_key, held: int = 3 $ }
record pool { held: int most: int }
  via unique
enum state = idle | busy
      subset far = idle
  subset near = busy
const most: int = 3
  var stray: int
interface Jobs
  rule r_op must then true
  op Get(key) → page
fn first(l: list[T] → T?
  | [] → none
  | [@x, etc] → x
  via unique
fn both(a: int) = a
  | 1 → 2
record held {
  a: int, # a field holds the comment that ends its line
  b: int
  # no field holds this one
}
";

#[test]
fn each_fault_is_one_error_its_line_owns_and_the_rest_of_the_file_reads() {
    let file = read(FAULTS);
    assert_eq!(
        errors(&file, FAULTS),
        [
            (3, "the line above takes no line under it"),
            (4, "no token starts with this character: `$`"),
            (5, "this does not read here: `most`, where `}` reads"),
            (8, "a line is indented one level under the line it is under"),
            (
                11,
                "this does not read here: `var`, where `given` or `via` reads",
            ),
            (
                13,
                "this does not read here: `rule`, where `op`, `given`, `via` or `...` reads",
            ),
            // The bracket open on line 15 takes the deeper lines after it
            // and is the one error, where a line that is not deeper stands.
            (
                19,
                "a `(` above is not closed here: a line inside a bracket is indented by more \
                 than the line that opens it, or starts with the bracket that closes it",
            ),
            (19, "a line with case lines under it ends here: `=`"),
            (
                24,
                "a comment has no place here: inside a bracket one stands on a line of its own \
                 before a field or an item of a value, or ends the line of one: `# no field holds \
                 this one`, where `}` reads",
            ),
        ]
        .map(|(line, text)| (line, text.to_owned()))
    );
    assert!(language().write(&file).is_err());
    // Every line has its place in the tree. A node whose head did not
    // read holds the error, and the lines under it read.
    let read: Vec<_> = file.tree().lines().iter().map(Line::is).collect();
    let [
        Ok(_),
        Err(_),
        Ok(_),
        Ok(pool),
        Ok(_),
        Ok(_),
        Ok(_),
        Ok(_),
        Ok(_),
        Ok(_),
    ] = read[..]
    else {
        panic!("{read:?}");
    };
    let Top(TopLine::Decl(Marked {
        decl: Decl(DeclIs::Record(pool)),
        ..
    })) = pool
    else {
        panic!("{pool:?}");
    };
    // It keeps the name it declares, so a use of `pool` finds it.
    let store = file.tree().store();
    let name = pool
        .name(store)
        .map(|id| Holds::<Name>::nodes(store).get(id).as_str());
    assert_eq!(name, Some("pool"));
    let pool = Holds::nodes(store).get(*pool);
    assert!(pool.head.is_err() && matches!(&pool.under[..], [line] if line.is().is_ok()));

    let unnamed = "record job {}\n";
    let file = language().read(FileId::of_design(0), unnamed);
    assert_eq!(
        errors(&file, unnamed),
        [(1, "a design file starts with the line `# fair`".to_owned())]
    );
    assert!(language().write(&file).is_err());
}

#[test]
fn language_version_pragma_requires_exact_match() {
    let versioned = "# fair 1.0\nconst c: int = 1\n";
    let file = language().read_project(FileId::of_design(0), versioned);
    assert_eq!(errors(&file, versioned), []);
    assert_eq!(file.version(), Some(crate::LanguageVersion::CURRENT));
    assert_eq!(language().write(&file).as_deref(), Ok(versioned));

    let missing_version = "# fair\nconst c: int = 1\n";
    let file = language().read_project(FileId::of_design(0), missing_version);
    assert_eq!(
        errors(&file, missing_version),
        [(
            1,
            "project.fair must declare the language version on line 1 (`# fair 1.0`)".to_owned()
        )]
    );
    assert!(language().write(&file).is_err());

    let wrong_version = "# fair 2.0\nconst c: int = 1\n";
    let file = language().read(FileId::of_design(0), wrong_version);
    assert_eq!(
        errors(&file, wrong_version),
        [(
            1,
            "file declares fair 2.0, but this fair-lang requires fair 1.0".to_owned()
        )]
    );
    assert!(language().write(&file).is_err());

    let bad_version = "# fair bogus\nconst c: int = 1\n";
    let file = language().read(FileId::of_design(0), bad_version);
    assert_eq!(
        errors(&file, bad_version),
        [(
            1,
            "invalid language version; expected `# fair 1.0`".to_owned()
        )]
    );
}

#[test]
fn one_bad_case_line_is_one_error_and_the_lines_around_it_read() {
    let text = "\
# fair
machine m over a on b initial c
  x on y
    z | g → h
    | else → stay
fn f(a: int) → int
  | 1 → 2
  a → 3
  | _ → 4
";
    let lines: Vec<_> = errors(&read(text), text).into_iter().map(|e| e.0).collect();
    assert_eq!(lines, [4, 8]);
}

#[test]
fn a_line_nested_or_as_long_as_no_line_is_read_is_one_error() {
    let deep = format!("{}a{}", "(".repeat(100_000), ")".repeat(100_000));
    let long = format!("a{}", " + a".repeat(200_000));
    let dots = format!("a{}", ".b".repeat(200_000));
    for value in [deep, long, dots] {
        let text = format!("# fair\nconst c: t = {value}\nconst d: t = 1\n");
        let found = errors(&read(&text), &text);
        let [(2, what)] = &found[..] else {
            panic!("{found:?}");
        };
        assert!(
            what.starts_with("this is nested more deeply than a line is read"),
            "{what}"
        );
    }
}

/// The node of the outline of `file` that declares `name`.
fn node(file: &File, name: &str) -> NodeRef {
    let mut todo: Vec<Spot> = file.tops().into_iter().map(|(spot, _)| spot).collect();
    while let Some(spot) = todo.pop() {
        let declared = file.declares(spot);
        if let (Some(slot), Some(declared)) = (spot.node(), declared)
            && declared.name().as_str() == name
        {
            return file.node(slot);
        }
        todo.extend(file.outline(spot).under().iter().map(|(spot, _)| *spot));
    }
    panic!("no node `{name}`");
}

#[test]
fn a_draft_changes_the_tree_and_writes_its_one_text() {
    let text = "\
# fair
component server
  var load: int
  var fleet: int
enum few =
  | one # the first
  | two
record r { a: int? = ?, b: int }
fn pick(x: int?) → int = ?
";
    let (language, file) = (language(), read(text));
    let mut draft = language.edit(&file);
    assert_eq!(draft.mark(node(&file, "load"), true), Ok(()));
    assert_eq!(
        draft
            .mark(node(&file, "fleet"), false)
            .map_err(|refused| refused.why),
        Err(Error::UNCHANGED)
    );
    assert_eq!(draft.add(node(&file, "few"), "three"), Ok(()));
    assert_eq!(draft.add(node(&file, "r"), "c: int = 0"), Ok(()));
    assert_eq!(
        draft
            .add(node(&file, "pick"), "c: int")
            .map_err(|refused| refused.why),
        Err(Error::FORM)
    );
    let unread = draft.add(node(&file, "r"), "c int");
    assert!(unread.is_err_and(|refused| refused.why.to_string().starts_with("it does not read")));
    assert_eq!(draft.resolve(node(&file, "r"), "7"), Ok(()));
    assert_eq!(draft.resolve(node(&file, "pick"), "5"), Ok(()));
    assert_eq!(
        draft
            .resolve(node(&file, "pick"), "5")
            .map_err(|refused| refused.why),
        Err(Error::NO_HOLE)
    );
    assert_eq!(
        draft.write().as_deref(),
        Ok("\
# fair
component server
  pub var load: int
  var fleet: int
enum few =
  | one # the first
  | two
  | three
record r { a: int? = 7, b: int, c: int = 0 }
fn pick(x: int?) → int = 5
")
    );
}

#[test]
fn lines_taken_from_one_draft_go_into_another_with_their_comments() {
    let text = "\
# fair
use std.sets { union }
section s
# about c
const c: int = 1
section t
const d: int = c
";
    let (language, file) = (language(), read(text));
    let sections = file.sections();
    let (Some(s), Some(t)) = (sections[1].head, sections[2].head) else {
        panic!("{sections:?}");
    };
    let mut from = language.edit(&file);
    let mut to = language.blank(FileId::of_design(1));
    let imports = from.lines(TopRun::Imports).expect("imports");
    let moved = from.take(TopRun::Section(s.decl)).expect("section");
    assert_eq!(to.put(PutAt::Start, &imports), Ok(()));
    assert_eq!(to.put(PutAt::End, &moved), Ok(()));
    let name = |text: &str| text.parse::<Name>().expect("a name");
    let union = name("union");
    let sets = "std/sets".parse::<FolderPath>().expect("a folder");
    to.import(&sets, Some(&union));
    let more = read("# fair\nconst e: int = 2\n");
    let more = language.edit(&more).lines(TopRun::Body).expect("body");
    assert_eq!(from.put(PutAt::EndOf(t.decl), &more), Ok(()));
    from.unuse(&FolderPath::top(), &union);
    from.unuse(&sets, &union);
    assert_eq!(
        from.write().as_deref(),
        Ok("# fair\nsection t\nconst d: int = c\nconst e: int = 2\n")
    );
    assert_eq!(
        to.write().as_deref(),
        Ok("# fair\nuse std.sets { union }\nsection s\n# about c\nconst c: int = 1\n")
    );
}

#[test]
fn each_path_of_a_file_is_written_anew_up_to_one_of_its_names() {
    let text = "\
# fair
use limits { most }
fn f(n: int) → record_of = a.b.state.done(record_of { n, most, kept = a.b.last })
";
    let (language, file) = (language(), read(text));
    let mut draft = language.edit(&file);
    let written = |draft: &mut Draft<'_>| {
        let paths = draft.paths();
        let names = paths.iter().map(|path| {
            let names = path.iter().map(|name| file.name_at(name.slot));
            let names = names.map(|name| name.expect("a name").to_string());
            names.collect::<Vec<_>>().join(".")
        });
        names.collect::<BTreeSet<_>>()
    };
    let expected = [
        "f",
        "n",
        "int",
        "record_of",
        "a.b.state.done",
        "most",
        "a.b.last",
    ];
    assert_eq!(written(&mut draft), expected.map(str::to_owned).into());

    let folder = ["x", "y"].map(|name| name.parse::<Name>().expect("a name"));
    for path in draft.paths() {
        let name = |at: usize| path.get(at).and_then(|name| file.name_at(name.slot));
        match (name(0).map(Name::as_str), path.as_slice()) {
            (Some("a"), [_, _, third, ..]) => assert_eq!(draft.qualify(*third, &[]), Ok(())),
            (Some("most"), [most]) => assert_eq!(draft.qualify(*most, &folder), Ok(())),
            _ => {}
        }
    }
    assert_eq!(
        draft.write().as_deref(),
        Ok("\
# fair
use limits { most }
fn f(n: int) → record_of = state.done(record_of { n, most = x.y.most, kept = last })
")
    );
}

#[test]
fn a_files_body_moved_whole_keeps_its_last_comments() {
    let (language, file) = (language(), read("# fair\nconst c: int = 1\n# the end\n"));
    let mut from = language.edit(&file);
    let mut to = language.blank(FileId::of_design(1));
    let body = from.take(TopRun::Body).expect("body");
    assert_eq!(to.put(PutAt::End, &body), Ok(()));
    assert_eq!(from.write().as_deref(), Ok("# fair\n"));
    assert_eq!(
        to.write().as_deref(),
        Ok("# fair\nconst c: int = 1\n# the end\n")
    );
}

#[test]
fn map_literals_parse_and_format_idempotently_beside_sets_and_empty_braces() {
    let input = "# fair\n\
        const empty_m: map[text, int] = {}\n\
        const one_m: map[text, int] = {\"a\":1}\n\
        const two_m: map[text, int] = {\"a\": 1, \"b\": 2}\n\
        const nested_m: map[text, map[text, bool]] = {\"k\": {\"x\": true, \"y\": false}}\n\
        const s_empty: set[int] = {}\n\
        const s_one: set[int] = {1}\n\
        const s_two: set[int] = {1,2}\n";
    let expected = "# fair\n\
        const empty_m: map[text, int] = {}\n\
        const one_m: map[text, int] = { \"a\": 1 }\n\
        const two_m: map[text, int] = { \"a\": 1, \"b\": 2 }\n\
        const nested_m: map[text, map[text, bool]] = { \"k\": { \"x\": true, \"y\": false } }\n\
        const s_empty: set[int] = {}\n\
        const s_one: set[int] = { 1 }\n\
        const s_two: set[int] = { 1, 2 }\n";
    let file = read(input);
    assert_eq!(errors(&file, input), []);
    let formatted = language()
        .write(&file)
        .expect("map literals format cleanly");
    assert_eq!(formatted, expected);
    // Idempotence: re-parsing and re-formatting produces identical bytes.
    let reparsed = read(&formatted);
    assert_eq!(errors(&reparsed, &formatted), []);
    assert_eq!(language().write(&reparsed).as_deref(), Ok(expected));
}

#[test]
fn multiline_map_literal_and_map_inside_record_format_idempotently() {
    let input = "# fair\n\
        record Boxed { label: text, items: map[text, int] }\n\
        const wrapped: Boxed = Boxed { label = \"ok\", items = {\"alpha\":1,\"beta\":2} }\n\
        const wide_map: map[text, int] = {\"first_long_key_name\": 100, \"second_long_key_name\": 200, \"third_long_key_name\": 300, \"fourth_long_key_name\": 400}\n";
    let expected = "# fair\n\
        record Boxed { label: text, items: map[text, int] }\n\
        const wrapped: Boxed = Boxed { label = \"ok\", items = { \"alpha\": 1, \"beta\": 2 } }\n\
        const wide_map: map[text, int] = {\n  \
          \"first_long_key_name\": 100,\n  \
          \"second_long_key_name\": 200,\n  \
          \"third_long_key_name\": 300,\n  \
          \"fourth_long_key_name\": 400\n\
        }\n";
    let file = read(input);
    assert_eq!(errors(&file, input), []);
    let formatted = language()
        .write(&file)
        .expect("multiline map formats cleanly");
    assert_eq!(formatted, expected);
    let reparsed = read(&formatted);
    assert_eq!(errors(&reparsed, &formatted), []);
    assert_eq!(language().write(&reparsed).as_deref(), Ok(expected));
}
