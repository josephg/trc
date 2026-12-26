//! Which of some names was meant by one that does not exist: `find_best_match_for_name` of rustc and its restricted
//! Damerau-Levenshtein distance (MIT or Apache-2.0). Only for errors.

/// The candidate that is most like `name`. Of several the first is taken, so they should be sorted. `limit`: how many
/// letters may differ, by default a third of them.
pub fn best_match<'a>(candidates: &[&'a str], name: &str, limit: Option<usize>) -> Option<&'a str> {
    let upper = name.to_uppercase();
    if let Some(same) = candidates.iter().find(|x| x.to_uppercase() == upper) {
        return Some(same);
    }
    let mut limit = limit.unwrap_or(name.chars().count().max(3) / 3);
    let mut best = None;
    for candidate in candidates {
        if let Some(distance) = distance(name, candidate, limit) {
            best = Some(*candidate);
            if distance == 0 {
                break;
            }
            limit = distance - 1;
        }
    }
    best
}

/// The same where a name that has the other one within it counts as more alike.
pub fn best_match_with_parts<'a>(candidates: &[&'a str], name: &str, limit: Option<usize>) -> Option<&'a str> {
    let upper = name.to_uppercase();
    if let Some(same) = candidates.iter().find(|x| x.to_uppercase() == upper) {
        return Some(same);
    }
    let mut limit = limit.unwrap_or(name.chars().count().max(3) / 3);
    let mut best = vec![];
    for candidate in candidates {
        match distance_with_parts(name, candidate, limit) {
            Some(0) => return Some(candidate),
            Some(distance) => {
                if distance < limit {
                    limit = distance;
                    best.clear();
                }
                best.push(*candidate);
            }
            None => {}
        }
    }
    match best[..] {
        [] => None,
        [only] => Some(only),
        _ => best_match(&best, name, Some(name.chars().count())),
    }
}

/// How many letters are to be added, taken out, replaced or exchanged with the next one, if these are at most `limit`.
pub fn distance(a: &str, b: &str, limit: usize) -> Option<usize> {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > limit {
        return None;
    }
    // Of the last three starts of `a` the distances to each start of `b`.
    let mut before_last = vec![];
    let mut last: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut current = vec![i];
        for j in 1..=b.len() {
            let replaced = last[j - 1] + (a[i - 1] != b[j - 1]) as usize;
            let mut least = replaced.min(last[j] + 1).min(current[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                let exchanged: usize = before_last[j - 2];
                least = least.min(exchanged + 1);
            }
            current.push(least);
        }
        before_last = std::mem::replace(&mut last, current);
    }
    Some(last[b.len()]).filter(|distance| *distance <= limit)
}

pub fn distance_with_parts(a: &str, b: &str, limit: usize) -> Option<usize> {
    let (n, m) = (a.chars().count(), b.chars().count());
    let is_far = n * 2 < m || m * 2 < n;
    let longer = m.abs_diff(n);
    let score = distance(a, b, limit + longer)? - longer;
    let score = if is_far {
        score + longer
    } else if score == 0 && longer > 0 {
        1
    } else {
        score + longer.div_ceil(2)
    };
    Some(score).filter(|score| *score <= limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances() {
        assert_eq!(distance("valeu", "value", 1), Some(1));
        assert_eq!(distance("abc", "abc", 0), Some(0));
        assert_eq!(distance("kitten", "sitting", 3), Some(3));
        assert_eq!(distance("kitten", "sitting", 2), None);
    }

    #[test]
    fn matches() {
        assert_eq!(best_match(&["left", "right"], "lft", None), Some("left"));
        assert_eq!(best_match(&["aaab", "aaabc"], "aaaa", None), Some("aaab"));
        assert_eq!(best_match(&["a", "b"], "long_name", None), None);
        assert_eq!(best_match(&["LIMIT"], "limit", None), Some("LIMIT"));
        assert_eq!(best_match_with_parts(&["force_capture", "capture"], "forced_capture", None), Some("force_capture"));
    }
}
