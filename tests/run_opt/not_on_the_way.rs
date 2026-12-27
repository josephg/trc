// flags: -O
// `let first = !less(..); if first ..`: a jump goes on at once to where the test leads. What is set on the way, `first`,
// got the value without the `!`: a stable sort by two keys put more than 20 elements in a wrong order (diskonaut).
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug)]
struct Entry {
    share: f64,
    name: u64,
}
#[inline(always)]
fn less(a: &Entry, b: &Entry) -> bool {
    let order = if a.share == b.share {
        a.name.cmp(&b.name)
    } else {
        b.share.partial_cmp(&a.share).unwrap()
    };
    order == Ordering::Less
}

/// One step of a merge. The pointers move on by what is said of the two.
#[inline(always)]
unsafe fn step<L: FnMut(&Entry, &Entry) -> bool>(
    mut left: *const Entry,
    mut right: *const Entry,
    to: *mut Entry,
    less: &mut L,
) -> (*const Entry, *const Entry, *mut Entry) {
    unsafe {
        let first = !less(&*right, &*left);
        let from = if first { left } else { right };
        std::ptr::copy_nonoverlapping(from, to, 1);
        right = right.wrapping_add(!first as usize);
        left = left.wrapping_add(first as usize);
        (left, right, to.add(1))
    }
}
#[inline(never)]
unsafe fn merge<L: FnMut(&Entry, &Entry) -> bool>(v: &[Entry], to: *mut Entry, less: &mut L) {
    unsafe {
        let half = v.len() / 2;
        let (mut left, mut right, mut to) = (v.as_ptr(), v.as_ptr().add(half), to);
        for _ in 0..half {
            (left, right, to) = step(left, right, to, less);
        }
    }
}

fn main() {
    let entry = |share: u32, name| Entry { share: share as f64, name };
    let halves = [entry(2, 1), entry(2, 3), entry(2, 5), entry(1, 1), entry(2, 2), entry(2, 4), entry(1, 6), entry(1, 7)];
    let mut merged = halves;
    unsafe { merge(&halves, merged.as_mut_ptr(), &mut |a: &Entry, b: &Entry| less(a, b)) };
    println!("{:?}", merged[..4].iter().map(|x| x.name).collect::<Vec<_>>());

    for len in [5, 21, 33, 50, 80, 200] {
        let mut v: Vec<Entry> = (0..len).map(|i| entry(i * 7919 % 3, i as u64 * 104729 % 101)).collect();
        v.sort_by(|a, b| {
            if a.share == b.share {
                a.name.cmp(&b.name)
            } else {
                b.share.partial_cmp(&a.share).unwrap()
            }
        });
        println!("{len}: {}", v.windows(2).all(|w| !less(&w[1], &w[0])));
    }
}
