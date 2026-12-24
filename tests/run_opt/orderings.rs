// Comparisons through `Ordering`, whose tests become comparisons of the values, also when a value changes in between.
use std::cmp::Ordering::{self, *};
#[inline(never)] fn all<T: Ord + Copy>(a: T, b: T) -> [bool; 9] { let c = a.cmp(&b); [c == Less, c == Equal, c == Greater, c != Less, c != Equal, c != Greater, c.is_lt(), c.is_ge(), c.is_le()] }
#[inline(never)] fn by<T: Ord>(a: T, b: T) -> u8 { match a.cmp(&b) { Less => 1, Equal => 2, Greater => 3 } }
#[inline(never)] fn late(mut a: u32, b: u32) -> (bool, u32) { let c = a.cmp(&b); a += b; if a > 9 { a = 1; } (c == Greater, a) }
#[inline(never)] fn turn(a: i16, b: i16) -> Ordering { a.cmp(&b).reverse().then(b.cmp(&3)) }
#[inline(never)] fn walk(v: &[i32], mut last: i32) -> [u32; 3] { let mut n = [0; 3]; for x in v { match x.cmp(&last) { Less => n[0] += 1, Equal => n[1] += 1, Greater => { n[2] += 1; last = *x; } } last -= 1; } n }
#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy, Debug)] struct P { a: u8, b: i64, c: char }
#[inline(never)] fn less(x: &P, y: &P) -> [bool; 4] { [x < y, x <= y, x > y, x >= y] }
#[inline(never)] fn max(x: P, y: P) -> P { if x.partial_cmp(&y) == Some(Greater) { x } else { y } }
fn main() {
    for (a, b) in [(1, 2), (2, 2), (3, 2)] { println!("{:?} {:?} {:?} {}{}{}", all(a, b), all(-a, -b), all(a as u8, b as u8), by(a as u64, b as u64), by(a as i8 - 4, b as i8 - 4), by(a == 2, b == 2)); }
    println!("{:?} {:?} {}{}{}", all(u64::MAX, 0), all(i64::MIN, i64::MAX), by('a', 'b'), by(1u128 << 70, 5), by(-1i128, 5));
    println!("{:?} {:?} {:?}", late(5, 3), late(3, 5), late(9, 1)); println!("{:?} {:?} {:?} {:?}", turn(1, 2), turn(2, 2), turn(3, 3), turn(4, 1));
    println!("{:?}", walk(&[3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8, 8, 7, 6, 6], 3));
    let p = [P { a: 1, b: 2, c: 'x' }, P { a: 1, b: -2, c: 'x' }, P { a: 0, b: 2, c: 'x' }, P { a: 1, b: 2, c: 'y' }];
    for x in &p { for y in &p { print!("{:?} {:?} ", less(x, y).map(|x| x as u8), max(*x, *y).c); } } println!();
    let mut v: Vec<u32> = (0..200).map(|i| i * 7919 % 263).collect(); v.sort_by(|a, b| b.cmp(a)); v.dedup(); let mut w = v.clone(); w.sort_unstable();
    println!("{:?} {:?} {:?}", &v[..9], w.binary_search(&w[77]), w.binary_search(&264)); println!("{:?}", (0..40).map(|x| w.partition_point(|y| *y < x * 7)).collect::<Vec<_>>());
}
