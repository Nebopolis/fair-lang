//! The owner of the solver's trees: the sorts, the store's nodes with the
//! heads and operations they apply, and the values a model gives, with the
//! relations that read two of them together (`Store::writes_value`,
//! `value_term`, `diagram`, `whole`, `same`, `Value::default`), which are
//! plain matches here.

pub(crate) mod data;
pub(crate) mod diagram;
pub(crate) mod handle;
pub(crate) mod head;
pub(crate) mod node;
pub(crate) mod num;
pub(crate) mod sort;
pub(crate) mod term;
pub(crate) mod value;
