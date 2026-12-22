// Traits of tuples of 1 to 12.
use std::hash::{Hash, Hasher};
use std::cmp::Ordering;
extern "C" { fn putchar(c: i32) -> i32; }
fn pc(c: u8) { unsafe { putchar(c as i32); } }
fn num(n: u64) { if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); }
struct Show;
impl Hasher for Show { fn finish(&self) -> u64 { 0 } fn write(&mut self, b: &[u8]) { for x in b { num(*x as u64); } pc(b' '); } }
fn all<T: Clone + PartialEq + Eq + PartialOrd + Ord + Hash + Default + std::fmt::Debug>(a: T, b: T) {
    let z = T::default(); z.hash(&mut Show); a.hash(&mut Show);
    let o = |x: Ordering| num((x as i8 + 1) as u64);
    o(a.cmp(&b)); o(b.cmp(&a)); o(a.clone().cmp(&a)); o(a.partial_cmp(&b).unwrap()); num((a == b) as u64); num((a != b) as u64); num((a < b) as u64); num((a >= b) as u64); num((a == a.clone()) as u64);
    let (l, h) = if a < b { (a, b) } else { (b, a) }; num((z <= l) as u64); num((h > l) as u64); pc(b'\n');
}
#[derive(PartialEq, PartialOrd)] struct Odd(f64);
fn main() {
    all((1u8,), (2u8,)); all((1u8, 'a'), (1u8, 'b')); all((1u8, 2u32, -3i64), (1u8, 2u32, -4i64)); all((1, true, "a", 'c'), (1, false, "b", 'd'));
    all((1, 2, 3, 4, 5), (1, 2, 3, 4, 6)); all((1, 2, 3, 4, 5, 6u8), (1, 2, 3, 4, 5, 6u8)); all((1, 2, 3, 4, 5, 6, 7u16), (1, 2, 3, 4, 5, 6, 0u16));
    all((1, 2, 3, 4, 5, 6, 7, 8u8), (1, 2, 3, 9, 5, 6, 7, 0u8)); all((0u8, 0u8, 0u8, 0u8, 0u8, 0u8, 0u8, 0u8, 1u8), (0, 0, 0, 0, 0, 0, 0, 0, 2));
    all((0u8, 0u8, 0u8, 0u8, 0u8, 0u8, 0u8, 0u8, 1u8, "x"), (0, 0, 0, 0, 0, 0, 0, 0, 1, "xy")); all((0u8, 0u8, 0u8, 0u8, 0u8, 0u8, 0u8, 0u8, 1u8, 2u8, ()), (0, 0, 0, 0, 0, 0, 0, 0, 1, 2, ()));
    all((0u8, 0u8, 0u8, 0u8, 0u8, 0u8, 0u8, 0u8, 1u8, 2u8, 3u8, (4u8, 5u16)), (0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, (4, 4)));
    let n = f64::NAN; let (a, b) = ((1, Odd(n)), (1, Odd(1.0))); num(a.partial_cmp(&b).is_none() as u64); num((a < b) as u64); num((a >= b) as u64); num((a != b) as u64); num((a.0 == b.0) as u64); num(((0, Odd(n)) < b) as u64); pc(b'\n');
}
