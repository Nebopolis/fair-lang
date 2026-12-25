//! Nearness by edit distance, for following a renamed name or a moved item.

/// The edit distance between two lists, of tokens or of a name's characters.
pub fn distance<T: PartialEq>(a: &[T], b: &[T]) -> usize {
    todo!()
}

/// The candidates whose names are nearest `name`, when near enough: at most a
/// third of the longer name changed.
pub fn closest<'r>(name: &str, cands: &[usize], name_of: impl Fn(usize) -> &'r str) -> Vec<usize> {
    todo!()
}
