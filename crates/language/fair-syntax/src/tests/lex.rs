//! The lexer at its boundary: text in, lines of tokens out.

use fair_base::Name;
use fair_lang_base::{Diags, FileId, Rational, Span, is_whole_decimal};
use strum::VariantArray as _;

use crate::lex::{LexLine, Lexed, LogicalLine};
use crate::token::{OpenClass, Tok, TokClass, Token};
use crate::{Comment, Kw, Punct, Spelled, Word};

fn read(text: &str) -> Lexed {
    Lexed::read(FileId::of_design(0), text)
}

/// Each line of `lexed` as what is written on it, none for a blank one.
fn written(lexed: &Lexed) -> Vec<Option<&LogicalLine>> {
    lexed.lines().iter().map(LexLine::written).collect()
}

/// The tokens of a text of one line.
fn tokens(text: &str) -> Vec<Tok> {
    let lexed = read(text);
    match written(&lexed)[..] {
        [Some(line)] => line.tokens().iter().map(Token::kind).cloned().collect(),
        ref other => panic!("{text:?} is not one written line: {other:?}"),
    }
}

#[test]
fn every_mark_and_keyword_reads_as_itself() {
    // A bracket that opens is read with the one that closes it, below.
    let opens = [Punct::LParen, Punct::LBracket, Punct::LBrace];
    for sym in Punct::VARIANTS.iter().filter(|sym| !opens.contains(sym)) {
        assert_eq!(tokens(sym.into_str()), [Tok::Sym(*sym)]);
    }
    for word in Kw::VARIANTS {
        assert_eq!(tokens(word.into_str()), [Tok::Kw(*word)]);
        // A member reads a keyword as the name that is its word.
        let name = word.into_str().parse::<Name>().ok();
        assert_eq!(name.as_ref().and_then(Kw::of), Some(*word));
        assert_eq!(
            Word::read(word.into_str()).map(Tok::from),
            Some(Tok::Kw(*word))
        );
    }
    assert_eq!(
        Word::read("of_2").map(Tok::from),
        "of_2".parse::<Name>().ok().map(Tok::Name)
    );
    assert!(Word::read("2x").is_none());
}

#[test]
fn a_quoted_name_is_the_name_a_bare_one_is_and_prints_back() {
    let name = |text: &str| match tokens(text).as_slice() {
        [Tok::Name(name)] => name.clone(),
        other => panic!("{text} is not one name: {other:?}"),
    };
    assert_eq!(name("`held`"), name("held"));
    assert_eq!(name("matches").as_str(), "matches");
    let quoted = name("`match`");
    assert_eq!(quoted.as_str(), "match");
    assert_eq!(Spelled(&quoted).to_string(), "`match`");
    assert_eq!(name(&Spelled(&quoted).to_string()), quoted);
    assert_eq!(Spelled(&name("held")).to_string(), "held");
    assert_eq!(tokens("{}").len(), 2);
}

#[test]
fn a_number_is_exact_with_its_unit() {
    let number = |text: &str| match tokens(text).as_slice() {
        [Tok::Number(n)] => (
            Rational::try_from(n.value()).ok(),
            is_whole_decimal(n.value()),
            n.unit().as_ref().map(ToString::to_string),
        ),
        other => panic!("{text} is not one number: {other:?}"),
    };
    assert_eq!(number("1_000"), (Some(Rational::from(1000)), true, None));
    assert_eq!(
        number("1.5s"),
        (Rational::of(3, 2).ok(), false, Some("s".into()))
    );
    assert_eq!(number("2.5e-3"), (Rational::of(1, 400).ok(), false, None));
    assert_eq!(
        number("5e9x"),
        (Some(Rational::from(5_000_000_000)), false, Some("x".into()))
    );
    assert_eq!(number("5`at`").2, Some("at".into()));
    for range in ["0..8", "1.5..2", "1...5"] {
        assert_eq!(tokens(range).len(), 3, "{range}");
    }
}

#[test]
fn a_text_is_unescaped() {
    let [Tok::Text(text)] = &tokens(r#""a\n\"b\\ d""#)[..] else {
        panic!("no text");
    };
    assert_eq!(text.whole().as_deref(), Some("a\n\"b\\ d"));
}

#[test]
fn what_does_not_read_is_one_bad_token_and_the_rest_still_reads() {
    for text in [
        "a $ b",
        "a \"open",
        r#"a "b\d" c"#,
        "a `open b",
        "`` b",
        "`a-b` c",
        "1_ b",
        "1__0",
        "5e - 3",
        "5on b",
        "5`at b",
        "_x b",
        "a − b",
        "\ta",
    ] {
        let lexed = read(&format!("{text}\nnext line\n"));
        let bad = |line: &LogicalLine| {
            let tokens = line.tokens().iter();
            tokens.filter(|t| t.kind().class().is_err()).count()
        };
        let lines = written(&lexed);
        assert_eq!(
            lines.iter().flatten().map(|line| bad(line)).sum::<usize>(),
            1,
            "{text}"
        );
        assert_eq!(Diags::of(&lexed).into_iter().count(), 1, "{text}");
        let [_, Some(next)] = lines[..] else {
            panic!("{text} did not leave the next line alone");
        };
        assert_eq!(next.tokens().len(), 2);
    }
    let huge = "9".repeat(60);
    assert!(!Diags::of(&read(&huge)).clean());
}

#[test]
fn lines_carry_depth_spans_and_comments() {
    let lexed = read("a\n\n    b # why\n # odd\n");
    let [Some(first), None, Some(deep), Some(odd)] = written(&lexed)[..] else {
        panic!("{lexed:?}");
    };
    assert_eq!((first.depth().levels(), deep.depth().levels()), (0, 2));
    assert_eq!(deep.comment().map(Comment::text), Some("why"));
    assert_eq!(
        deep.tokens().first().map(Token::span),
        Some(Span::between(FileId::of_design(0), 7, 8))
    );
    // An odd indent is a bad first token, and the line keeps its place.
    assert!(matches!(
        odd.tokens().first().map(Token::kind),
        Some(Tok::Bad(_))
    ));
    assert_eq!(odd.comment().map(Comment::text), Some("odd"));
}

#[test]
fn a_line_goes_on_while_a_bracket_is_open_and_an_unclosed_one_costs_one_line() {
    // Brackets in a text open nothing. A deeper line and a
    // line that starts with the closing bracket go on, at any indent, and
    // a blank line between them says nothing.
    let text = "a(\"(\" [\n     b,\n\n  c\n]\n) d # end\n  e\n";
    let lexed = read(text);
    let [Some(joined), Some(under)] = written(&lexed)[..] else {
        panic!("{lexed:?}");
    };
    assert!(Diags::of(&lexed).clean());
    assert_eq!(joined.tokens().len(), 10);
    assert_eq!(joined.comment().map(Comment::text), Some("end"));
    assert_eq!(joined.span(), Span::between(FileId::of_design(0), 0, 32));
    // A token of a later physical line keeps its bytes in the file.
    assert_eq!(
        joined.tokens().get(4).map(Token::span),
        Some(Span::between(FileId::of_design(0), 13, 14))
    );
    assert_eq!((under.depth().levels(), under.tokens().len()), (1, 1));

    // A line that is not deeper ends an open bracket: one error, at that
    // line, and the line reads as a new one. So does the end of the file.
    for text in ["a(b,\n  c\nd(e)\n", "a\nd(e) [\n"] {
        let lexed = read(text);
        let found: Vec<_> = Diags::of(&lexed).into_iter().collect();
        let [diag] = found[..] else {
            panic!("{text}: {found:?}");
        };
        assert_eq!(diag.at().start(), 9, "{text}");
        let [Some(_), Some(next)] = written(&lexed)[..] else {
            panic!("{lexed:?}");
        };
        assert_eq!(next.tokens().first().map(Token::kind), tokens("d").first());
    }

    // A comment inside a bracket is a token: one that ends a line stands
    // before the `,` that ends the line's tokens, and one on a line of its
    // own stands where it is.
    let classes = |text: &str| -> Vec<_> {
        let kinds = tokens(text).into_iter();
        kinds.map(|tok| tok.class().ok()).collect()
    };
    let (comma, close) = (TokClass::sym(Punct::Comma), TokClass::sym(Punct::RParen));
    assert_eq!(
        classes("a(b, # one\n  # two\n  c)\n")[2..],
        [
            TokClass::open(OpenClass::NAME),
            TokClass::open(OpenClass::BESIDE),
            comma,
            TokClass::open(OpenClass::ABOVE),
            TokClass::open(OpenClass::NAME),
            close
        ]
        .map(Some)
    );
}

#[test]
fn adjacent_tokens_that_read_as_another_token_are_found() {
    let sym = TokClass::sym;
    let joined = |a: TokClass, b: TokClass| a.then(b).joined().is_some();
    assert!(!joined(sym(Punct::LBrace), sym(Punct::Bar)));
    assert!(joined(sym(Punct::Period), sym(Punct::Range)));
    assert!(joined(sym(Punct::Eventually), sym(Punct::Le)));
    // Two words stand apart by a blank, as `_` and a word do.
    let (name, number) = (
        TokClass::open(OpenClass::NAME),
        TokClass::open(OpenClass::NUMBER),
    );
    assert!(!joined(number, name));
    assert!(!joined(TokClass::kw(Kw::Match), name));
    assert!(!joined(sym(Punct::Underscore), TokClass::kw(Kw::When)));
    assert!(!joined(sym(Punct::LBrace), sym(Punct::RBrace)));
    assert!(!joined(sym(Punct::Minus), sym(Punct::Lt)));
    // `->` reads as the ASCII spelling of `→`, which is no token.
    assert!(joined(sym(Punct::Minus), sym(Punct::Gt)));
    assert!(!joined(sym(Punct::Bar), sym(Punct::RBrace)));
    assert!(!joined(name, sym(Punct::LBracket)));
    assert!(!joined(sym(Punct::Minus), number));
}
