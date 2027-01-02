//! The terms that what is said states a part to be.

use std::collections::HashSet;
use std::hash::Hash;

use fair_base::OutOfRange;
use fair_lang_base::Rational;

use crate::answer::{Checked, Defect, Unanswered};
use crate::linear::{Linear, LinearBound};
use crate::store::head::{Moving, SeqOp, SetOp, Symbol};
use crate::store::node::Node;
use crate::store::sort::held::{AnySort, Sort};
use crate::store::sort::{SortForm, TermId};
use crate::store::term::Store;

use super::said::{Reads, Said, number};
use super::{Part, ReadOff};

/// The most terms stated beside one part that are read.
const STATED: usize = 32;

/// The most values of a finite sort tried for one part.
const FIN_VALUES: usize = 32;

/// The most sets a member is picked from for one part.
const MEMBER_SETS: usize = 3;

impl<K: Clone + Eq + Hash> ReadOff<'_, K> {
    /// The term that `said` unconditionally equates `of` to (`of = term` or `of ≤ term ∧ term ≤ of`).
    pub(super) fn stated_exact(
        &mut self,
        of: TermId,
        said: &[Said],
    ) -> Result<Option<TermId>, Unanswered> {
        let open = self.open.clone();
        Ok(self
            .musts_of(of, said, &open, true)?
            .into_iter()
            .next()
            .map(|(_, v)| v))
    }

    /// The term that what is said has `part` be (for non-collection, non-data sorts).
    /// When `must_only` is true, requires at least one conditional equality (`musts`).
    pub(super) fn stated(
        &mut self,
        part: Part,
        said: &[Said],
        must_only: bool,
    ) -> Result<Option<TermId>, Unanswered> {
        if self.is_made(part.of) {
            return Ok(None);
        }
        let Some(holds) = self.of_part(part.of, said) else {
            return Ok(None);
        };
        if must_only && self.musts(part.of, holds)?.is_empty() {
            return Ok(None);
        }
        let of = part.of;
        let sort = self.store.sort(of);
        if sort == Sort::BOOL {
            let no = self.store.konst(false);
            let fails = self.store.subst(holds, of, no)?;
            return Ok(Some(self.store.not(fails)));
        }
        let mut terms = self.candidates(of, holds)?;
        if let SortForm::Fin(fin) = sort.0 {
            for value in fin.values().take(FIN_VALUES) {
                let term = self.store.value(value);
                if !terms.contains(&term) {
                    terms.push(term);
                }
            }
        }
        let default = part.least.or_else(|| self.plain(of));
        self.first_met(of, holds, &terms, default)
    }

    fn is_collection(&self, of: TermId) -> bool {
        match self.store.sort(of).0 {
            SortForm::Set(_) | SortForm::Map(_) => true,
            SortForm::Seq(seq) => self.store.element_of(seq) != Sort::CHAR,
            _ => false,
        }
    }

    fn is_made(&self, of: TermId) -> bool {
        let sort = self.store.sort(of);
        self.is_collection(of)
            || (matches!(sort.0, SortForm::Any(_)) && self.store.data(sort).is_some())
    }

    /// Non-strict bound `of ≤ term` (`true`) or `of ≥ term` (`false`) closed in `self.context`.
    fn num_bound_side(
        &mut self,
        of: TermId,
        lit: TermId,
        all: &mut Reads<'_>,
    ) -> Result<Option<(TermId, bool)>, Unanswered> {
        let (node, is_so) = match &self.store.get(lit).node {
            Node::Not(not) => (&self.store.get(not.of()).node, false),
            node => (node, true),
        };
        let Node::AtMost(at_most) = node else {
            return Ok(None);
        };
        let bound = if is_so {
            &at_most.sides().holds
        } else {
            &at_most.sides().fails
        };
        let Some((sum, 0, is_upper)) = linear_bound(bound, of)? else {
            return Ok(None);
        };
        let term = self.store.num(sum);
        Ok(self.is_closed_of(of, term, all).then_some((term, is_upper)))
    }

    /// All candidate terms for `of` read off `holds`: terms stated beside it (including
    /// ends of comparisons, substrings/prefixes/suffixes, supersets, and values differing
    /// from disequalities) and members picked from sets `holds` places `of` in.
    pub(super) fn candidates(
        &mut self,
        of: TermId,
        holds: TermId,
    ) -> Result<Vec<TermId>, Unanswered> {
        let mut terms = self.beside(of, holds)?;
        if self.context.is_empty() {
            for picked in self.in_set_candidates(of, holds)? {
                if !terms.contains(&picked) {
                    terms.push(picked);
                }
            }
        }
        Ok(terms)
    }

    /// What `holds` has `of` be under a condition, where that is so, and else the first
    /// of `terms` with which `holds` does where `of` is it, falling back to `default`
    /// when only conditional equalities (`musts`) are present.
    pub(super) fn first_met(
        &mut self,
        of: TermId,
        holds: TermId,
        terms: &[TermId],
        default: Option<TermId>,
    ) -> Result<Option<TermId>, Unanswered> {
        let mut musts = self.musts(of, holds)?;
        let (mut others, mut fallback, mut solved) =
            (Vec::with_capacity(terms.len()), Vec::new(), false);
        for &term in terms {
            let at = self.store.subst(holds, of, term)?;
            let met = self.store.read_made(at)?;
            match self.store.truth_of(met) {
                Some(false) => fallback.push((term, met)),
                Some(true) => {
                    others.push((term, met));
                    solved = true;
                    break;
                }
                None if self.is_collection(of)
                    && self.store.conjuncts(met).into_iter().all(|c| {
                        matches!(&self.store.get(c).node, Node::Every(e) if e.set() == term
                            || matches!(self.store.seq_app(e.set()), Some((SeqOp::Members(_), &[s])) if s == term))
                    }) =>
                {
                    others.push((term, met));
                    solved = true;
                    break;
                }
                None => others.push((term, met)),
            }
        }
        if others.is_empty() {
            others = fallback;
        }
        if !solved
            && !musts.is_empty()
            && let Some(base) = default
            && !others.iter().any(|(t, _)| *t == base)
        {
            let at = self.store.subst(holds, of, base)?;
            others.push((base, self.store.read_made(at)?));
        }
        let Some(mut found) = others
            .last()
            .map(|&(last, _)| last)
            .or_else(|| musts.pop().map(|(_, v)| v))
        else {
            return Ok(None);
        };
        let skip_musts = self.is_made(of);
        for &(term, met) in others.iter().rev().skip(1) {
            if (!skip_musts || !musts.iter().any(|(_, v)| *v == term))
                && (musts.is_empty() || !self.store.contains_universe(met))
            {
                found = self.store.choice(met, term, found);
            }
        }
        for (is_so, value) in musts.into_iter().rev() {
            found = self.store.choice(is_so, value, found);
        }
        Ok(Some(found))
    }

    /// Each value that `holds` has `of` be, with the condition under which it does.
    pub(super) fn musts(
        &mut self,
        of: TermId,
        holds: TermId,
    ) -> Result<Vec<(TermId, TermId)>, Unanswered> {
        let holds = self.store.read_made(holds)?;
        let around = self.open.clone();
        if !self.open.contains(&of) {
            self.open.push(of);
        }
        let said = self.said(holds);
        let open = std::mem::replace(&mut self.open, around);
        self.musts_of(of, &said, &open, false)
    }

    fn musts_of(
        &mut self,
        of: TermId,
        said: &[Said],
        open: &[TermId],
        unconditional: bool,
    ) -> Result<Vec<(TermId, TermId)>, Unanswered> {
        let (own, mut all) = ([of], Reads::of(open));
        let mut reads = Reads::of(&own);
        let (mut found, mut upper, mut lower) = (Vec::new(), Vec::new(), Vec::new());
        for one in said {
            if !one.under.is_empty()
                || (unconditional && !one.unless.is_empty())
                || one.unless.iter().any(|t| all.is(self.store, *t))
            {
                continue;
            }
            let value =
                if let Some((term, is_upper)) = self.num_bound_side(of, one.holds, &mut all)? {
                    let (own, other) = if is_upper {
                        (&mut upper, &lower)
                    } else {
                        (&mut lower, &upper)
                    };
                    if other.iter().any(|(u, t)| *t == term && *u == one.unless) {
                        Some(term)
                    } else {
                        own.push((one.unless.clone(), term));
                        None
                    }
                } else if let Node::Same(same) = &self.store.get(one.holds).node {
                    let (a, b) = same.sides();
                    let mut values = Vec::new();
                    self.paired((of, a), b, false, &mut reads, &mut values)?;
                    self.paired((of, b), a, false, &mut reads, &mut values)?;
                    values
                        .into_iter()
                        .find(|&v| self.is_closed_of(of, v, &mut all))
                } else {
                    None
                };
            if let Some(value) = value {
                let is_none = self.store.or(one.unless.iter().copied());
                let is_so = self.store.not(is_none);
                found.push((is_so, value));
                if unconditional || self.store.truth_of(is_so) == Some(true) {
                    break;
                }
            }
        }
        Ok(found)
    }

    fn is_closed_of(&self, of: TermId, term: TermId, all: &mut Reads<'_>) -> bool {
        self.store
            .get(term)
            .free
            .iter()
            .all(|n| self.context.contains(n))
            && self.store.sort(term) == self.store.sort(of)
            && !all.is(self.store, term)
    }

    /// The values that `holds` states of the variable `of`.
    pub(super) fn values(
        &mut self,
        (holds, of): (TermId, TermId),
        deep: usize,
    ) -> Result<Vec<TermId>, Unanswered> {
        let around = self.open.clone();
        self.open.push(of);
        let mut values = self.beside(of, holds)?;
        self.open = around;
        // A term that a truth is beside may be one part of what it is.
        if values.is_empty() || self.store.sort(of) == Sort::BOOL {
            values.clear();
            let part = Part { of, least: None };
            let made = self.settled((holds, of), vec![part], deep)?;
            values.extend(made.filter(|made| !values.contains(made)));
        }
        Ok(values)
    }

    /// The terms that `holds` sets beside `of`, which read no part that is open and no
    /// variable bound in `holds`.
    pub(super) fn beside(&mut self, of: TermId, holds: TermId) -> Result<Vec<TermId>, Unanswered> {
        let open = self.open.clone();
        let mut all = Reads::of(&open);
        let (mut found, mut differing) = (Vec::new(), Vec::new());
        self.walk_reading(of, holds, true, |this, _, node, is_so, reads| {
            let target = if is_so { &mut found } else { &mut differing };
            for term in this.set_beside(of, (node, is_so), reads)? {
                if this.is_closed_of(of, term, &mut all) && !target.contains(&term) {
                    target.push(term);
                }
            }
            Ok(())
        })?;
        for term in differing {
            if !found.contains(&term) {
                found.push(term);
            }
        }
        found.truncate(STATED);
        Ok(found)
    }

    /// Visits subterms of `root` that read `of` with polarity (`is_so`), invoking `visit`.
    fn walk_reading(
        &mut self,
        of: TermId,
        root: TermId,
        is_so: bool,
        mut visit: impl FnMut(&mut Self, TermId, &Node, bool, &mut Reads<'_>) -> Result<(), Unanswered>,
    ) -> Result<(), Unanswered> {
        let own = [of];
        let mut reads = Reads::of(&own);
        let (mut seen, mut todo) = (HashSet::new(), vec![(self.store.read_made(root)?, is_so)]);
        while let Some((t, is_so)) = todo.pop() {
            if !seen.insert((t, is_so)) || !reads.is(self.store, t) {
                continue;
            }
            let node = self.store.get(t).node.clone();
            visit(self, t, &node, is_so, &mut reads)?;
            let next_so = is_so != matches!(node, Node::Not(_));
            todo.extend(
                Store::<K>::parts(&node)
                    .into_iter()
                    .rev()
                    .map(|p| (p, next_so)),
            );
        }
        Ok(())
    }

    /// The terms of its sort that `node` alone sets beside `of`, where it is to hold or fail.
    pub(super) fn set_beside(
        &mut self,
        of: TermId,
        (node, is_so): (&Node, bool),
        reads: &mut Reads<'_>,
    ) -> Result<Vec<TermId>, Unanswered> {
        let mut found = Vec::new();
        match node {
            Node::Same(same) => {
                let (a, b) = same.sides();
                let mut direct = Vec::new();
                self.paired((of, a), b, is_so, reads, &mut direct)?;
                self.paired((of, b), a, is_so, reads, &mut direct)?;
                if is_so {
                    for (side, other) in [(a, b), (b, a)] {
                        if let Some((SeqOp::Moves(Moving::Take | Moving::Drop), args)) =
                            self.store.seq_app(side)
                            && args.first() == Some(&of)
                        {
                            direct.push(other);
                        }
                    }
                    found.extend(direct);
                } else {
                    for term in direct {
                        self.differing_from(of, term, &mut found)?;
                    }
                }
            }
            Node::AtMost(at_most) => {
                let bound = if is_so {
                    &at_most.sides().holds
                } else {
                    &at_most.sides().fails
                };
                if let Some((sum, offset, _)) = linear_bound(bound, of)? {
                    let end = if offset == 0 {
                        sum
                    } else {
                        sum.plus(&Linear::constant(i128::from(offset).into()), 1.into())?
                    };
                    found.push(self.store.num(end));
                } else if is_so && let Some(other) = self.same_length_seq(bound, of) {
                    found.push(other);
                }
            }
            Node::App(app) if is_so => {
                if let (Symbol::Seq(head), &[a, b]) = (app.head(), app.args())
                    && head.op == SeqOp::Contains
                    && a == of
                {
                    found.push(b);
                }
            }
            Node::Every(every)
                if is_so
                    && (every.set() == of
                        || matches!(self.store.seq_app(every.set()), Some((SeqOp::Members(_), &[s])) if s == of)) =>
            {
                let mut body = every.body();
                if let Node::Or(or) = &self.store.get(body).node {
                    let parts = or.parts().to_vec();
                    let member = self.store.in_set(every.var(), every.set());
                    let not_in = self.store.not(member);
                    let rest: Vec<_> = parts.into_iter().filter(|p| *p != not_in).collect();
                    if let [only] = rest.as_slice() {
                        body = *only;
                    }
                }
                if let Some(app) = self.store.app(body)
                    && app.head() == Symbol::Member
                    && let &[member, superset] = app.args()
                    && member == every.var()
                {
                    found.push(superset);
                }
            }
            _ => {}
        }
        let sort = self.store.sort(of);
        found.retain(|term| self.store.sort(*term) == sort);
        Ok(found)
    }

    /// Values of the sort of `of` that differ from `term` (for `of ≠ term`).
    fn differing_from(
        &mut self,
        of: TermId,
        term: TermId,
        found: &mut Vec<TermId>,
    ) -> Result<(), Unanswered> {
        match self.store.sort(of).0 {
            SortForm::Num(_) => {
                let next = self
                    .store
                    .linear(term)
                    .plus(&Linear::constant(1.into()), 1.into())?;
                found.extend([self.store.num(next), self.store.int(0), self.store.int(1)]);
            }
            SortForm::Char => found.extend([self.store.char('a'), self.store.char('b')]),
            SortForm::Fin(fin) => {
                found.extend(
                    fin.values()
                        .map(|v| self.store.value(v))
                        .filter(|&v| v != term)
                        .take(2),
                );
            }
            SortForm::Seq(seq) => {
                found.push(self.store.listed(seq, &[]));
                if let Some(elem) = self.plain_of(self.store.element_of(seq), 1) {
                    let single = self.store.listed(seq, &[elem]);
                    let longer =
                        self.store
                            .seq_built(seq, SeqOp::Moves(Moving::Join), &[term, single]);
                    found.extend([single, longer]);
                }
            }
            SortForm::Set(set) => {
                found.push(self.store.set_op(SetOp::listed(set), &[]));
                if let Some(elem) = self.plain_of(self.store.member_of(set), 1) {
                    found.push(self.store.set_op(SetOp::listed(set), &[elem]));
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Members picked from sets that `holds` places `of` in (`of ∈ S`, `S = { of }`, or
    /// `∃ x ∈ S · ... of = f(x) ...`), each with a sound choice fact that rules no input out.
    pub(super) fn in_set_candidates(
        &mut self,
        of: TermId,
        holds: TermId,
    ) -> Result<Vec<TermId>, Unanswered> {
        let open = self.open.clone();
        let mut all = Reads::of(&open);
        let holds_read = self.store.read_made(holds)?;
        let top_conjuncts = self.store.conjuncts(holds_read);
        let (mut direct_sets, mut exists_in) = (Vec::new(), Vec::new());
        self.walk_reading(of, holds_read, true, |this, term, node, is_so, reads| {
            if !is_so {
                return Ok(());
            }
            let mut push_set = |set: TermId| {
                if this.is_pickable_set(set, &mut all) && !direct_sets.contains(&set) {
                    direct_sets.push(set);
                }
            };
            match node {
                Node::App(a) if a.head() == Symbol::Member => {
                    if let &[x, set] = a.args()
                        && x == of
                    {
                        push_set(set);
                    }
                }
                Node::Same(s) => {
                    for (single, set) in [s.sides(), (s.sides().1, s.sides().0)] {
                        if this.store.app(single).is_some_and(|a| {
                            matches!(a.head(), Symbol::Set(SetOp::Listed(_))) && a.args() == [of]
                        }) {
                            push_set(set);
                        }
                    }
                }
                Node::Not(n) => {
                    if let Node::Every(e) = this.store.get(n.of()).node.clone()
                        && this.is_pickable_set(e.set(), &mut all)
                        && reads.is(this.store, e.body())
                    {
                        let body = this.store.not(e.body());
                        let top = top_conjuncts.contains(&term).then_some(term);
                        exists_in.push((e.set(), e.var(), body, top));
                    }
                }
                Node::Every(e)
                    if this.is_pickable_set(e.set(), &mut all)
                        && reads.is(this.store, e.body()) =>
                {
                    exists_in.push((e.set(), e.var(), e.body(), None));
                }
                _ => {}
            }
            Ok(())
        })?;
        let mut found = Vec::new();
        for set in direct_sets.into_iter().take(MEMBER_SETS) {
            if let Some(args) = self.store.written_set(set).map(<[TermId]>::to_vec) {
                for arg in args {
                    if self.is_closed_of(of, arg, &mut all) && !found.contains(&arg) {
                        found.push(arg);
                    }
                }
            } else {
                let var = self.local(self.store.sort(of));
                found.extend(self.pick_from_set(set, var, (of, var), holds_read, None)?);
            }
        }
        for (set, var, body, top_exists) in exists_in.into_iter().take(MEMBER_SETS) {
            let Some(var_num) = number(self.store, var) else {
                continue;
            };
            self.context.push(var_num);
            let terms = self.beside(of, body)?;
            self.context.pop();
            for f_var in terms {
                if !self.store.get(f_var).free.contains(&var_num) {
                    continue;
                }
                if let Some(f_w) = self.pick_from_set(
                    set,
                    var,
                    (of, f_var),
                    holds_read,
                    top_exists.map(|ex| (ex, body)),
                )? {
                    if !found.contains(&f_w) {
                        found.push(f_w);
                    }
                    break;
                }
            }
        }
        Ok(found)
    }

    /// Introduces a witness `w` for `set` via `(∀ fresh ∈ set · ¬Q(fresh)) ∨ (w ∈ set ∧ Q(w))`.
    fn pick_from_set(
        &mut self,
        set: TermId,
        var: TermId,
        (of, f_var): (TermId, TermId),
        holds: TermId,
        unwrap: Option<(TermId, TermId)>,
    ) -> Result<Option<TermId>, Unanswered> {
        let sort = self.store.sort(var);
        let (w, fresh) = (self.named(sort), self.local(sort));
        let mut at_var = |target: TermId| -> Result<(TermId, TermId), Unanswered> {
            let f_t = self.store.subst(f_var, var, target)?;
            let h_t = match unwrap {
                Some((ex, body)) => {
                    let bt = self.store.subst(body, var, target)?;
                    self.store.subst(holds, ex, bt)?
                }
                None => holds,
            };
            Ok((f_t, self.store.subst(h_t, of, f_t)?))
        };
        let ((_, q_var), (f_w, q_w)) = (at_var(fresh)?, at_var(w)?);
        if self.store.counts_by(q_w, &[w]) {
            return Ok(None);
        }
        let not_q = self.store.not(q_var);
        let (none_in, in_s) = (
            self.store.every(set, fresh, not_q),
            self.store.in_set(w, set),
        );
        let has_w = self.store.and([in_s, q_w]);
        self.facts.push(self.store.or([none_in, has_w]));
        Ok(Some(f_w))
    }

    /// Whether `set` is a closed finite set that reads no open part.
    fn is_pickable_set(&self, set: TermId, all: &mut Reads<'_>) -> bool {
        self.store.get(set).free.is_empty()
            && !all.is(self.store, set)
            && self.store.universe_of(set).is_none()
    }

    /// What of `other` stands where `of` does in `side`, where the two are one.
    /// When `congruence` is true, also matches arguments of equal function applications as
    /// candidate terms (not forced equalities).
    fn paired(
        &mut self,
        (of, side): (TermId, TermId),
        other: TermId,
        congruence: bool,
        reads: &mut Reads<'_>,
        found: &mut Vec<TermId>,
    ) -> Result<(), Unanswered> {
        if side == of {
            found.push(other);
            return Ok(());
        }
        let made = self.store.app(side).and_then(|app| match app.head() {
            Symbol::Make(head) => Some((head.sort, head.place, app.args().to_vec())),
            _ => None,
        });
        if let Some((sort, place, args)) = made {
            for (nth, arg) in args.into_iter().enumerate() {
                if reads.is(self.store, arg) {
                    let field = self.field_of((sort, place, nth), other)?;
                    self.paired((of, arg), field, congruence, reads, found)?;
                }
            }
            return Ok(());
        }
        if let (Some(a), Some(b)) = (self.store.app(side), self.store.app(other))
            && congruence
            && a.head() == b.head()
            && a.args().len() == b.args().len()
        {
            for (arg_a, arg_b) in a.args().to_vec().into_iter().zip(b.args().to_vec()) {
                if reads.is(self.store, arg_a) {
                    self.paired((of, arg_a), arg_b, true, reads, found)?;
                }
            }
        }
        Ok(())
    }

    /// The field `nth` of `of` where it is of the variant at `place`.
    pub(super) fn field_of(
        &mut self,
        (sort, place, nth): (AnySort, usize, usize),
        of: TermId,
    ) -> Result<TermId, Unanswered> {
        if let Some(app) = self.store.app(of)
            && matches!(app.head(), Symbol::Make(head) if head.place == place)
        {
            return Ok(app.args()[nth]);
        }
        if let Node::Ite(ite) = &self.store.get(of).node {
            let [cond, then, other] = ite.parts();
            let is_other = |t: TermId| {
                self.store
                    .app(t)
                    .is_some_and(|a| matches!(a.head(), Symbol::Make(h) if h.place != place))
            };
            if is_other(then) {
                return self.field_of((sort, place, nth), other);
            }
            if is_other(other) {
                return self.field_of((sort, place, nth), then);
            }
            let (then, other) = (
                self.field_of((sort, place, nth), then)?,
                self.field_of((sort, place, nth), other)?,
            );
            return Ok(self.store.choice(cond, then, other));
        }
        let read = *self
            .store
            .data(self.store.sort(of))
            .and_then(|d| d.variants().get(place)?.get(nth))
            .ok_or(Defect::UNREAD)?;
        self.apply(read, of)
    }

    /// Where `bound` compares `length(of)` with `length(other)` for a sequence `other` of the same sort.
    fn same_length_seq(&self, bound: &LinearBound, of: TermId) -> Option<TermId> {
        let mut terms = bound.form().terms();
        let (Some((v1, c1)), Some((v2, c2)), None) = (terms.next(), terms.next(), terms.next())
        else {
            return None;
        };
        if bound.limit() != Rational::from(0) || c1 != c2.checked_neg().ok()? {
            return None;
        }
        let len_arg = |id| match self.store.seq_app(id) {
            Some((SeqOp::Length, &[seq])) => Some(seq),
            _ => None,
        };
        let (s1, s2) = (len_arg(v1.id)?, len_arg(v2.id)?);
        let other = (s1 == of).then_some(s2).or((s2 == of).then_some(s1))?;
        (self.store.sort(other) == self.store.sort(of)).then_some(other)
    }
}

/// The bound on `of` from `bound`: `(end, offset, is_upper)` with offset -1/1/0.
fn linear_bound(bound: &LinearBound, of: TermId) -> Checked<Option<(Linear, i8, bool)>> {
    let mut open = bound.form().terms().filter(|(v, _)| v.id == of);
    let (Some((v, by)), None) = (open.next(), open.next()) else {
        return Ok(None);
    };
    let (one, less) = (Rational::from(1), Rational::from(-1));
    if bound.integral() && by != one && by != less {
        return Ok(None);
    }
    let diff = Linear::constant(bound.limit()).plus(&Linear::of(bound.form().without(v)), less)?;
    let sum =
        Linear::constant(0.into()).plus(&diff, one.checked_div(by).map_err(|_| OutOfRange)?)?;
    let is_upper = by > 0.into();
    let offset = if !bound.order().is_strict() {
        0
    } else if is_upper {
        -1
    } else {
        1
    };
    Ok(Some((sum, offset, is_upper)))
}
