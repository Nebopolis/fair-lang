//! What the tests of std's text share: they compute what it states from the text
//! itself.

use fair_interp::eval::Eval;
use fair_sema::model::declared::kind;
use fair_value::EvalValue;

/// The words of `text`, each with what stands after it up to the next.
pub(crate) fn words(text: &str) -> impl Iterator<Item = (&str, &str)> {
    let apart = |c: char| !c.is_alphanumeric() && c != '_';
    text.split_inclusive(apart)
        .map(move |part| part.split_at(part.trim_end_matches(apart).len()))
}

/// The consts of the design `text` whose name starts with `named`, each with
/// whether it is true.
pub(crate) fn truths(text: &str, named: &str) -> Vec<(String, Result<bool, String>)> {
    let within = fair_deliver::fixture::design(&[("a/x.fair", text)]).interpreted;
    let consts = within.model().declared_by_design::<kind::Const>();
    let truth = |of: fair_sema::model::declared::Declared<'_, kind::Const>| {
        let holds = of.sound().ok_or("the design does not read")?;
        match Eval::over(&within).value(holds.root()) {
            Ok(value) => match value.into_raw() {
                EvalValue::Truth(holds) => Ok(holds),
                other => Err(format!("{other:?}")),
            },
            Err(why) => Err(format!("{:?}", why.into_raw())),
        }
    };
    consts
        .filter(|declared| declared.name().as_str().starts_with(named))
        .map(|declared| (declared.name().to_string(), truth(declared)))
        .collect()
}
