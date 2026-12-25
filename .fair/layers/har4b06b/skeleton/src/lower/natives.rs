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
        todo!()
    }
}

impl<'s> Computes<'s> for ModelNatives<'_, '_, 's> {
    fn compute(&mut self, f: FnSym<'s>, args: &[fair_solve::Value]) -> Option<fair_solve::Value> {
        todo!()
    }

    fn again(&mut self) {
        todo!()
    }
}

/// What a theory builds of the arguments of a native: a term, or why it
/// has none.
type Built<'m, 's> = Option<Result<Term<'s>, NoTerm<'m>>>;

/// A built term, or the reason the solver refused it.
fn done<'m, 's, T: Into<Term<'s>>, E: Into<NoTerm<'m>>>(
    made: Result<T, E>,
) -> Result<Term<'s>, NoTerm<'m>> {
    todo!()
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
        todo!()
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
        todo!()
    }

    /// The first place of `x` in `list`, as the optional `sort`: none where
    /// it is no element of it.
    fn index_of(
        &mut self,
        list: Sx<'s, SeqS>,
        x: Term<'s>,
        sort: &Sort<'m, 's>,
    ) -> Result<Term<'s>, NoTerm<'m>> {
        todo!()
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
        todo!()
    }

    /// The number `x` without its sign.
    fn absolute_of(&mut self, x: Number<'s>) -> Result<Term<'s>, NoTerm<'m>> {
        todo!()
    }

    /// The path without its last segment: trailing `'/'` characters are
    /// stripped first, then no `'/'` gives `""`, a last `'/'` at index 0 gives
    /// `"/"`, and otherwise the prefix before that last `'/'`.
    fn path_parent(&mut self, path: Sx<'s, SeqS>) -> Result<Term<'s>, NoTerm<'m>> {
        todo!()
    }
}

/// The natives the theories own: the length, the optional reads of lists
/// and maps, the sequences' operations and the paths' root test. Each of
/// the others gives none, so the interpreter reads the call as any other.
impl<'m, 's> CoreNatives<'m> for Solving<'m, '_, 's> {
    fn length(&mut self, of: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn sees(
        &mut self,
        _: Value<'m, 's>,
        _: Value<'m, 's>,
        _: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn first(&mut self, list: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn index(
        &mut self,
        list: Value<'m, 's>,
        of: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn take(
        &mut self,
        list: Value<'m, 's>,
        n: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn drop(
        &mut self,
        list: Value<'m, 's>,
        n: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn nth(
        &mut self,
        list: Value<'m, 's>,
        n: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn insert_at(
        &mut self,
        list: Value<'m, 's>,
        n: Value<'m, 's>,
        v: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn replace_at(
        &mut self,
        list: Value<'m, 's>,
        n: Value<'m, 's>,
        v: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn flatten(&mut self, lists: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn zip(
        &mut self,
        _: Value<'m, 's>,
        _: Value<'m, 's>,
        _: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn split_once(
        &mut self,
        _: Value<'m, 's>,
        _: Value<'m, 's>,
        _: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn starts_with(
        &mut self,
        text: Value<'m, 's>,
        of: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn under(
        &mut self,
        _: Value<'m, 's>,
        _: Value<'m, 's>,
        _: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn path_text(&mut self, path: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn lines(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn split_lines(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn trim(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn paragraphs(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn absolute(&mut self, path: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn plain(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn parent(&mut self, path: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn extension(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn base_name(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn stem(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn join_path(
        &mut self,
        _: Value<'m, 's>,
        _: Value<'m, 's>,
        _: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn abs(&mut self, n: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn lookup(
        &mut self,
        map: Value<'m, 's>,
        key: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn keys(&mut self, map: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn values(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn entries(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn set_of(&mut self, list: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn dedupe(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn ordered_union(
        &mut self,
        _: Value<'m, 's>,
        _: Value<'m, 's>,
        _: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn fresh_name(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn union_all(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn head(
        &mut self,
        text: Value<'m, 's>,
        n: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn tail(
        &mut self,
        text: Value<'m, 's>,
        n: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn ends_with(
        &mut self,
        text: Value<'m, 's>,
        of: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn contains(
        &mut self,
        text: Value<'m, 's>,
        of: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn trim_end(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn lower(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn words(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn chars(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn decimal(&mut self, n: Value<'m, 's>, sort: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn parse_decimal(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }

    fn median(&mut self, _: Value<'m, 's>, _: &Sort<'m, 's>) -> Option<Value<'m, 's>> {
        todo!()
    }
}
