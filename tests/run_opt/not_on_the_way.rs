// flags: -O
// `let first = !less(..); if first ..`: a jump goes on at once to where the test leads. What is set on the way, `first`,
// got the value without the `!`: a stable sort by two keys put more than 20 elements in a wrong order (diskonaut).
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug)]
struct Entry {
    share: f64,
    name: u64,
}
fn order(a: &Entry, b: &Entry) -> Ordering {
    if a.share == b.share {
        a.name.cmp(&b.name)
    } else {
        b.share.partial_cmp(&a.share).unwrap()
    }
}

/// Merges the sorted halves of `v`.
#[inline(never)]
fn merged(v: &[Entry], less: &mut impl FnMut(&Entry, &Entry) -> bool) -> Vec<u64> {
    let (mut left, mut right) = (v.as_ptr(), v[v.len() / 2..].as_ptr());
    let mut names = vec![];
    for _ in 0..v.len() / 2 {
        unsafe {
            let first = !less(&*right, &*left);
            let from = if first { left } else { right };
            names.push((*from).name);
            right = right.wrapping_add(!first as usize);
            left = left.wrapping_add(first as usize);
        }
    }
    names
}

fn main() {
    let entry = |share: u32, name| Entry { share: share as f64, name };
    let halves = [entry(2, 1), entry(2, 3), entry(2, 5), entry(1, 1), entry(2, 2), entry(2, 4), entry(1, 6), entry(1, 7)];
    println!("{:?}", merged(&halves, &mut |a, b| order(a, b) == Ordering::Less));

    for len in [5, 21, 33, 50, 80, 200] {
        let mut v: Vec<Entry> = (0..len).map(|i| entry(i * 7919 % 3, i as u64 * 104729 % 101)).collect();
        v.sort_by(order);
        let sorted = v.windows(2).all(|w| order(&w[0], &w[1]) != Ordering::Greater);
        println!("{len}: {sorted}, first {:?}, last {:?}", v[0], v[v.len() - 1]);
    }
}
