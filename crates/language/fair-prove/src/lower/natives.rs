//! Functions: a callable of the design at the sorts of one call, which the
//! solver reads by its contract or the checker computes; the natives of
//! std's core the theories own as their operations; and the functions the
//! checker computes, held at the values it computes in each model.

use std::rc::Rc;

use indexmap::IndexMap;

use fair_interp::interp::handles::Calling;
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::interp::theory::CoreNatives;
use fair_solve::{Computes, Family, FnSym, IntS, MapS, Number, SeqS, Sx, Term};

use super::{DataLayouts, Encoding, Lowered, NoTerm, Solving, Sort, Value};

/// A callable, with the one family every function of it is of, so a law's
/// trigger at its parameters' sorts matches its applications at others.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Callee<'m, 's> {
    /// The callable.
    pub(crate) of: Calling<'m>,
    /// Its family of functions.
    pub(crate) family: Family<'s>,
    /// Whether the checker computes it at known arguments.
    pub(crate) computed: bool,
}

/// A callable at the sorts of one call, as the solver holds it.
#[derive(Debug)]
pub(crate) struct Function<'m, 's> {
    /// The callable.
    pub(crate) of: Calling<'m>,
    /// The solver's function.
    pub(crate) f: FnSym<'s>,
    /// The sort of each argument.
    pub(crate) takes: Vec<Sort<'m, 's>>,
    /// The sort it gives.
    pub(crate) gives: Sort<'m, 's>,
}

/// What the domain's function of a callable is, or why it has none.
pub(crate) type Func<'m, 's> = Result<Rc<Function<'m, 's>>, NoTerm<'m>>;

/// A function the checker computes at the values a model gives its
/// arguments.
#[derive(Debug)]
pub(crate) enum Native<'m, 's> {
    /// A callable the checker computes.
    Call(Rc<Function<'m, 's>>),
    /// That one value comes before another, as evaluation orders values of
    /// the sort.
    Before(Sort<'m, 's>),
}

/// The functions the checker computes, read at the values a search gives
/// their arguments, as a question asks them.
pub(crate) struct ModelNatives<'r, 'm, 's> {
    /// The functions, as the domain made them.
    pub(crate) natives: &'r IndexMap<FnSym<'s>, Native<'m, 's>>,
    /// The laid-out parts of each data sort.
    pub(crate) layouts: &'r DataLayouts<'m, 's>,
    /// The interpretation whose natives compute them.
    pub(crate) within: &'m Interpreted,
    /// The first fault reading a value back met.
    pub(crate) fault: Option<NoTerm<'m>>,
}

impl<'m, 's> ModelNatives<'_, 'm, 's> {
    /// The evaluation values the solver's `args` are, of `sorts`; none where
    /// one has no value, as an opaque value no model is read for.
    fn given(
        &mut self,
        args: &[fair_solve::Value],
        sorts: &[Sort<'m, 's>],
    ) -> Option<Vec<fair_value::EvalValue>> {
        let mut given = Vec::with_capacity(args.len());
        for (one, sort) in args.iter().zip(sorts) {
            match sort.read_back(one, self.layouts, None) {
                Ok(Some(value)) => given.push(value),
                Ok(None) => return None,
                Err(why) => {
                    self.fault.get_or_insert(why);
                    return None;
                }
            }
        }
        Some(given)
    }
}

impl<'s> Computes<'s> for ModelNatives<'_, '_, 's> {
    fn compute(&mut self, f: FnSym<'s>, args: &[fair_solve::Value]) -> Option<fair_solve::Value> {
        let natives = self.natives;
        match natives.get(&f)? {
            Native::Call(function) => {
                let given = self.given(args, &function.takes)?;
                let value = function.of.compute(self.within, &given)?;
                match function
                    .gives
                    .model_value(self.within.model(), self.layouts, &value)
                {
                    Ok(model) => model,
                    Err(why) => {
                        self.fault.get_or_insert(why);
                        None
                    }
                }
            }
            Native::Before(sort) => {
                let sorts = [Rc::clone(sort), Rc::clone(sort)];
                let given = self.given(args, &sorts)?;
                let [a, b] = <[_; 2]>::try_from(given).ok()?;
                Some(fair_solve::Value::Bool(a < b))
            }
        }
    }

    fn again(&mut self) {
        self.fault = None;
    }
}

/// What a theory builds of the arguments of a native: a term, or why it
/// has none.
type Built<'m, 's> = Option<Result<Term<'s>, NoTerm<'m>>>;

/// A built term, or the reason the solver refused it.
fn done<'m, 's, T: Into<Term<'s>>, E: Into<NoTerm<'m>>>(
    made: Result<T, E>,
) -> Result<Term<'s>, NoTerm<'m>> {
    made.map(Into::into).map_err(Into::into)
}

impl<'m, 's> Solving<'m, '_, 's> {
    /// The value a theory builds of the `N` arguments of a native, of
    /// `sort`: the first argument with no term gives its reason, and a
    /// theory that reads the arguments no way gives none.
    fn native<const N: usize>(
        &mut self,
        args: [Value<'m, 's>; N],
        sort: &Sort<'m, 's>,
        build: impl FnOnce(&mut Self, [Lowered<'m, 's>; N]) -> Built<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        let mut given = Vec::with_capacity(N);
        for arg in args {
            match arg {
                Ok(one) => given.push(one),
                Err(why) => return Some(Err(why)),
            }
        }
        let given = <[Lowered<'m, 's>; N]>::try_from(given).ok()?;
        let made = build(self, given)?;
        Some(made.map(|term| Lowered::of(term, sort)))
    }

    /// The element of `list` at `place`, as the optional `sort`: none where
    /// the place is not within the list.
    fn placed(
        &mut self,
        list: Sx<'s, SeqS>,
        element_sort: &Sort<'m, 's>,
        place: Sx<'s, IntS>,
        sort: &Sort<'m, 's>,
    ) -> Result<Term<'s>, NoTerm<'m>> {
        let length = self.engine.length(list);
        let zero = self.engine.int(0);
        let from = self.engine.le(zero, place)?;
        let below = self.engine.lt(place, length)?;
        let within = self.engine.and(&[from, below]);
        let element = self.engine.at(list, place);
        let some = sort.optional(self, Some(Lowered::of(element, element_sort)))?;
        let none = sort.optional(self, None)?;
        Ok(self.engine.ite(within, some.term(), none.term())?)
    }

    /// The first place of `x` in `list`, as the optional `sort`: none where
    /// it is no element of it.
    fn index_of(
        &mut self,
        list: Sx<'s, SeqS>,
        x: Term<'s>,
        sort: &Sort<'m, 's>,
    ) -> Result<Term<'s>, NoTerm<'m>> {
        let place = self.engine.index(list, x)?;
        let zero = self.engine.int(0);
        let found = self.engine.le(zero, place)?;
        let int = Rc::new(Encoding::Int);
        let some = sort.optional(self, Some(Lowered::of(place, &int)))?;
        let none = sort.optional(self, None)?;
        Ok(self.engine.ite(found, some.term(), none.term())?)
    }

    /// What `map` holds under `key`, as the optional `sort`: none where it
    /// is no key of it.
    fn looked_up(
        &mut self,
        map: Sx<'s, MapS>,
        held_sort: &Sort<'m, 's>,
        key: Term<'s>,
        sort: &Sort<'m, 's>,
    ) -> Result<Term<'s>, NoTerm<'m>> {
        let keys = self.engine.keys(map);
        let held = self.engine.member(key, keys)?;
        let value = self.engine.get(map, key)?;
        let none = sort.optional(self, None)?;
        // An optional of an optional is that optional, so what the map holds is one already.
        if held_sort.solver(self.engine)? == sort.solver(self.engine)? {
            return Ok(self.engine.ite(held, value, none.term())?);
        }
        let some = sort.optional(self, Some(Lowered::of(value, held_sort)))?;
        Ok(self.engine.ite(held, some.term(), none.term())?)
    }

    /// The number `x` without its sign.
    fn absolute_of(&mut self, x: Number<'s>) -> Result<Term<'s>, NoTerm<'m>> {
        let zero = Number::Int(self.engine.int(0));
        let signed = self.engine.le(zero, x)?;
        let minus = self.engine.scale(-1, x)?;
        Ok(self.engine.ite(signed, Term::from(x), Term::from(minus))?)
    }

    /// The path without its last segment: trailing `'/'` characters are
    /// stripped first, then no `'/'` gives `""`, a last `'/'` at index 0 gives
    /// `"/"`, and otherwise the prefix before that last `'/'`.
    fn path_parent(&mut self, path: Sx<'s, SeqS>) -> Result<Term<'s>, NoTerm<'m>> {
        let slash = self.engine.char('/');
        let trimmed = self.engine.trim_end(path, slash)?;
        let last = self.engine.last_index(trimmed, slash)?;
        let zero = self.engine.int(0);
        let none_found = self.engine.lt(last, zero)?;
        let at_root = self.engine.same(last, zero)?;
        let empty = self.engine.text("");
        let root = self.engine.text("/");
        let prefix = self.engine.take(path, last);
        let found = self
            .engine
            .ite(at_root, Term::from(root), Term::from(prefix))?;
        Ok(self.engine.ite(none_found, Term::from(empty), found)?)
    }
}

/// The natives the theories own: the length, the optional reads of lists
/// and maps, the sequences' operations and the paths' root test. Each of
/// the others gives none, so the interpreter reads the call as any other.
impl<'m, 's> CoreNatives<'m> for Solving<'m, '_, 's> {
    fn length(&mut self, of: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        Some(match of {
            Ok(of) => of.sort().length(self, &of, sort),
            Err(why) => Err(why),
        })
    }

    fn sees(
        &mut self,
        _: Value<'m, 's>,
        _: Value<'m, 's>,
        _: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        None
    }

    fn first(&mut self, list: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        self.native([list], sort, |w, [list]| {
            let elem = list.sort().element().ok()?;
            let list = list.narrow().ok()?;
            let zero = w.engine.int(0);
            Some(w.placed(list, &elem, zero, sort))
        })
    }

    fn index(
        &mut self,
        list: Value<'m, 's>,
        of: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        self.native([list, of], sort, |w, [list, x]| {
            Some(w.index_of(list.narrow().ok()?, x.term(), sort))
        })
    }

    fn take(
        &mut self,
        list: Value<'m, 's>,
        n: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        self.native([list, n], sort, |w, [list, n]| {
            Some(done(Ok::<_, NoTerm<'m>>(
                w.engine.take(list.narrow().ok()?, n.narrow().ok()?),
            )))
        })
    }

    fn drop(
        &mut self,
        list: Value<'m, 's>,
        n: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        self.native([list, n], sort, |w, [list, n]| {
            Some(done(Ok::<_, NoTerm<'m>>(
                w.engine.drop(list.narrow().ok()?, n.narrow().ok()?),
            )))
        })
    }

    fn nth(
        &mut self,
        list: Value<'m, 's>,
        n: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        self.native([list, n], sort, |w, [list, n]| {
            let elem = list.sort().element().ok()?;
            Some(w.placed(list.narrow().ok()?, &elem, n.narrow().ok()?, sort))
        })
    }

    fn insert_at(
        &mut self,
        list: Value<'m, 's>,
        n: Value<'m, 's>,
        v: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        self.native([list, n, v], sort, |w, [list, n, v]| {
            Some(done(w.engine.insert_at(
                list.narrow().ok()?,
                n.narrow().ok()?,
                v.term(),
            )))
        })
    }

    fn replace_at(
        &mut self,
        list: Value<'m, 's>,
        n: Value<'m, 's>,
        v: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        self.native([list, n, v], sort, |w, [list, n, v]| {
            Some(done(w.engine.replace_at(
                list.narrow().ok()?,
                n.narrow().ok()?,
                v.term(),
            )))
        })
    }

    fn flatten(&mut self, lists: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        self.native([lists], sort, |w, [lists]| {
            let lists_seq: Sx<'s, SeqS> = lists.narrow().ok()?;
            Some(done(w.engine.flatten(lists_seq)))
        })
    }

    fn zip(
        &mut self,
        _: Value<'m, 's>,
        _: Value<'m, 's>,
        _: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        None
    }

    fn split_once(
        &mut self,
        _: Value<'m, 's>,
        _: Value<'m, 's>,
        _: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        None
    }

    fn starts_with(
        &mut self,
        text: Value<'m, 's>,
        of: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        self.native([text, of], sort, |w, [a, b]| {
            Some(done(
                w.engine.starts_with(a.narrow().ok()?, b.narrow().ok()?),
            ))
        })
    }

    fn under(
        &mut self,
        _: Value<'m, 's>,
        _: Value<'m, 's>,
        _: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        None
    }

    fn path_text(&mut self, path: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        Some(path.map(|path| Lowered::of(path.term(), sort)))
    }

    fn lines(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn split_lines(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn trim(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn paragraphs(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn absolute(&mut self, path: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        self.native([path], sort, |w, [path]| {
            let root = w.engine.text("/");
            Some(done(w.engine.starts_with(path.narrow().ok()?, root)))
        })
    }

    fn plain(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn parent(&mut self, path: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        self.native([path], sort, |w, [path]| {
            let path = path.narrow().ok()?;
            Some(w.path_parent(path))
        })
    }

    fn extension(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn base_name(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn stem(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn join_path(
        &mut self,
        _: Value<'m, 's>,
        _: Value<'m, 's>,
        _: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        None
    }

    fn abs(&mut self, n: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        self.native([n], sort, |w, [n]| Some(w.absolute_of(n.narrow().ok()?)))
    }

    fn lookup(
        &mut self,
        map: Value<'m, 's>,
        key: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        self.native([map, key], sort, |w, [map, key]| {
            let held = map.sort().held().ok()?;
            Some(w.looked_up(map.narrow().ok()?, &held, key.term(), sort))
        })
    }

    fn keys(&mut self, map: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        self.native([map], sort, |w, [map]| {
            Some(done(Ok::<_, NoTerm<'m>>(w.engine.keys(map.narrow().ok()?))))
        })
    }

    fn values(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn entries(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn set_of(&mut self, list: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        self.native([list], sort, |w, [list]| {
            Some(done(Ok::<_, NoTerm<'m>>(
                w.engine.members(list.narrow().ok()?),
            )))
        })
    }

    fn dedupe(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn ordered_union(
        &mut self,
        _: Value<'m, 's>,
        _: Value<'m, 's>,
        _: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        None
    }

    fn fresh_name(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn union_all(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn head(
        &mut self,
        text: Value<'m, 's>,
        n: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        self.take(text, n, sort)
    }

    fn tail(
        &mut self,
        text: Value<'m, 's>,
        n: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        self.native([text, n], sort, |w, [text, n]| {
            let (text, n): (Sx<'s, SeqS>, Sx<'s, IntS>) = (text.narrow().ok()?, n.narrow().ok()?);
            let length = w.engine.length(text);
            Some(match w.engine.sub(length, n) {
                Ok(from) => Ok(Term::from(w.engine.drop(text, from))),
                Err(why) => Err(NoTerm::from(why)),
            })
        })
    }

    fn ends_with(
        &mut self,
        text: Value<'m, 's>,
        of: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        self.native([text, of], sort, |w, [a, b]| {
            Some(done(w.engine.ends_with(a.narrow().ok()?, b.narrow().ok()?)))
        })
    }

    fn contains(
        &mut self,
        text: Value<'m, 's>,
        of: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        self.native([text, of], sort, |w, [a, b]| {
            Some(done(w.engine.contains(a.narrow().ok()?, b.narrow().ok()?)))
        })
    }

    fn trim_end(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn lower(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn words(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn chars(&mut self, t: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        self.native([t], sort, |w, [t]| {
            Some(Ok(Term::from(w.engine.singly(t.narrow().ok()?))))
        })
    }

    fn decimal(&mut self, n: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        self.native([n], sort, |w, [n]| {
            Some(Ok(Term::from(w.engine.decimal(n.narrow().ok()?))))
        })
    }

    fn parse_decimal(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }

    fn median(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        None
    }
}
