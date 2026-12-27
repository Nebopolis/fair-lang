//! Temporary: a term in words.
use crate::store::head::{Combine, MapOp, SeqOp, SetOp, Symbol};
use crate::store::node::Node;
use crate::store::sort::TermId;
use crate::store::term::Store;
use std::hash::Hash;

thread_local!(static LEFT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

pub(crate) fn told<K: Clone + Eq + Hash>(s: &Store<K>, t: TermId) -> String {
    LEFT.with(|l| l.set(400));
    say(s, t, 40)
}

fn say<K: Clone + Eq + Hash>(s: &Store<K>, t: TermId, deep: usize) -> String {
    let left = LEFT.with(|l| { l.set(l.get().saturating_sub(1)); l.get() });
    if deep == 0 || left == 0 {
        return "…".into();
    }
    let d = deep - 1;
    let list = |ts: &[TermId], by: &str| {
        ts.iter().map(|x| say(s, *x, d)).collect::<Vec<_>>().join(by)
    };
    let node = &s.get(t).node;
    match node {
        Node::Constant(c) => format!("{c:?}").replace("Constant", ""),
        Node::Own(_) => match Store::<K>::parts(node).as_slice() {
            [] => format!("v{}", t.index()),
            [x] => format!("wit({})", say(s, *x, d)),
            _ => "?".into(),
        },
        Node::Local(_) => format!("x{}", s.get(t).free.first().copied().unwrap_or(0)),
        Node::Not(n) => format!("¬{}", say(s, n.of(), d)),
        Node::And(a) => format!("({})", list(a.parts(), " ∧ ")),
        Node::Or(a) => format!("({})", list(a.parts(), " ∨ ")),
        Node::Sum(l) => {
            let ts: Vec<String> = (l.sum().terms()).map(|(v, c)| format!("{c}*{}", say(s, v.id, d))).collect();
            format!("[{}+{:?}]", ts.join("+"), l.sum().k()).replace("Rational ", "")
        }
        Node::AtMost(a) => {
            let b = &a.sides().holds;
            let ts: Vec<String> = (b.form().terms()).map(|(v, c)| format!("{c}*{}", say(s, v.id, d))).collect();
            format!("[{} ≤ {:?}]", ts.join("+"), b.limit()).replace("Rational ", "")
        }
        Node::Same(p) => {
            let (a, b) = p.sides();
            format!("{} = {}", say(s, a, d), say(s, b, d))
        }
        Node::Ite(p) => {
            let [c, a, b] = p.parts();
            format!("if({}, {}, {})", say(s, c, d), say(s, a, d), say(s, b, d))
        }
        Node::Every(e) => {
            let u = if s.universe_of(e.set()).is_some() { "U:" } else { "" };
            format!("∀{}∈{u}{}·{}", say(s, e.var(), d), say(s, e.set(), d), say(s, e.body(), d))
        }
        Node::Forall(_) | Node::Product(_) | Node::Within(_) => format!("other({})", list(&Store::<K>::parts(node), ", ")),
        Node::App(a) => {
            if let Some((v, p)) = s.hidden_pred(node) {
                return format!("hid[{}|{}]({})", say(s, v, d), say(s, p, d), list(a.args(), ", "));
            }
            let head = match a.head() {
                Symbol::Fn(f) => {
                    let held = if s.held(t).is_some() { "!" } else { "" };
                    { let all = format!("{f:?}"); let n: String = all.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect(); format!("f{n}{held}") }
                }
                Symbol::Member => return format!("{}∈{}", say(s, a.args()[0], d), say(s, a.args()[1], d)),
                Symbol::Size => "size".into(),
                Symbol::Set(SetOp::Combined(Combine::Union)) => return format!("({})", list(a.args(), " ∪ ")),
                Symbol::Set(SetOp::Combined(c)) => format!("{c:?}"),
                Symbol::Set(SetOp::Listed(_)) => return format!("{{{}}}", list(a.args(), ", ")),
                Symbol::Set(SetOp::Range(_)) => "range".into(),
                Symbol::Map(m) => match m.op {
                    MapOp::Empty => "[]".into(),
                    MapOp::Keys(_) => "keys".into(),
                    MapOp::Get => "get".into(),
                },
                Symbol::Seq(q) => match q.op {
                    SeqOp::Members(_) => "mem".into(),
                    op => format!("{op:?}"),
                },
                Symbol::Make(m) => format!("mk{}", m.place),
                Symbol::Decimal(_) => "dec".into(),
            };
            format!("{head}({})", list(a.args(), ", "))
        }
    }
}
