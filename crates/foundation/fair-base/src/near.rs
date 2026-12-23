//! Nearness by edit distance, for following a renamed name or a moved item.

/// The edit distance between two lists, of tokens or of a name's characters.
pub fn distance<T: PartialEq>(a: &[T], b: &[T]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (diagonal + usize::from(x != y))
                .min(above + 1)
                .min(row[j] + 1);
            diagonal = above;
        }
    }
    row[b.len()]
}

/// The candidates whose names are nearest `name`, when near enough: at most a
/// third of the longer name changed.
pub fn closest<'r>(name: &str, cands: &[usize], name_of: impl Fn(usize) -> &'r str) -> Vec<usize> {
    let a: Vec<char> = name.chars().collect();
    let mut best: Option<usize> = None;
    let mut at = Vec::new();
    for &j in cands {
        let b: Vec<char> = name_of(j).chars().collect();
        let d = distance(&a, &b);
        if d.saturating_mul(3) > a.len().max(b.len()) {
            continue;
        }
        match best {
            Some(bd) if d > bd => {}
            Some(bd) if d == bd => at.push(j),
            _ => {
                best = Some(d);
                at.clear();
                at.push(j);
            }
        }
    }
    at
}
