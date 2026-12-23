//! `Vec`: filled by `push`, sorted by the library and by a merge sort of our own, of integers and of records.
static mut SIZE: usize = 400000;
/// The size of the work, read so that no compiler knows it.
fn size() -> usize { unsafe { core::ptr::read_volatile(&raw const SIZE) } }
/// A small random generator (xorshift).
struct Rng { s: u64 }
impl Rng { fn next(&mut self) -> u64 { self.s ^= self.s << 13; self.s ^= self.s >> 7; self.s ^= self.s << 17; self.s } }

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Rec { key: u32, name: Vec<u8> }

fn merge_sort<T: Ord + Clone>(v: Vec<T>) -> Vec<T> {
    if v.len() < 2 { return v; }
    let mut left = v;
    let right = left.split_off(left.len() / 2);
    let (a, b) = (merge_sort(left), merge_sort(right));
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i] <= b[j] { out.push(a[i].clone()); i += 1; } else { out.push(b[j].clone()); j += 1; }
    }
    out.extend_from_slice(&a[i..]);
    out.extend_from_slice(&b[j..]);
    out
}
fn main() {
    let n = size();
    let mut r = Rng { s: 99 };
    let mut v = Vec::new();
    for _ in 0..n { v.push(r.next() >> 20); }
    let own = merge_sort(v.clone());
    let mut lib = v.clone();
    lib.sort();
    assert!(own == lib);
    v.sort_by(|a, b| (b % 1000).cmp(&(a % 1000)).then(a.cmp(b)));
    let mut recs: Vec<Rec> = (0..n / 8).map(|_| { let k = r.next(); Rec { key: (k % 5000) as u32, name: k.to_le_bytes()[..(k >> 60) as usize % 8].to_vec() } }).collect();
    recs = merge_sort(recs);
    recs.dedup_by_key(|x| x.key);
    let h = v.iter().step_by(97).chain(lib.iter().rev().step_by(89)).fold(0u64, |h, x| h.wrapping_mul(31).wrapping_add(*x));
    println!("{h} {} {}", recs.len(), recs.iter().map(|x| x.name.len()).sum::<usize>());
}
