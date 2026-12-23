// What the real files of core need: bounds of associated types, results known before the closure, builtin methods as paths.

trait Shape { type Item; fn get(&self) -> Self::Item; }
struct A(u8); impl Shape for A { type Item = u8; fn get(&self) -> u8 { self.0 } }
fn eq<P: Shape<Item: PartialEq + Copy>>(a: P, b: P) -> bool { let x = a.get(); let y = x; x == b.get() && y == x }
fn sum<I: Iterator<Item: Into<u32>>>(i: I) -> u32 { let mut s = 0; for x in i { s += x.into(); } s }
const fn mul(a: u8, b: u8) -> u8 { u8::wrapping_mul(a, b) }
const fn all(a: i64, b: i64) -> i64 { i64::wrapping_neg(i64::wrapping_sub(i64::wrapping_add(a, b), <i64>::wrapping_mul(a, b))) }
const M: u8 = mul(100, 3); const Q: i64 = all(i64::MAX, 3);
const L: usize = str::len("four") + <[u8]>::len(&[1, 2]);
fn main() {
    assert!(eq(A(3), A(3)) && !eq(A(3), A(4)) && M == 44 && Q == all(i64::MAX, 3) && L == 6);
    assert!(sum([1u8, 200, 100].into_iter()) == 301);
    let f = u32::wrapping_add; assert!(f(u32::MAX, 2) == 1 && u128::wrapping_sub(0, 1) == u128::MAX);
    let v = [250u8, 7, 9]; let r: u8 = v.iter().fold(0, |a, b| a.wrapping_add(*b)); assert!(r == 10);
    let mut it = v.iter().map(|x| *x as u32).rev(); assert!(it.size_hint() == (3, Some(3)) && it.next() == Some(9) && it.next_back() == Some(250));
    let c = [1, 2].iter().chain([3, 4].iter()); assert!(c.size_hint() == (4, Some(4)) && c.rev().map(|x| *x).fold(0, |a, b| a * 10 + b) == 4321);
    assert!([1, 5, 3].iter().rposition(|x| *x == 5) == Some(1) && [1, 2, 2].is_sorted() && ![2, 1].iter().is_sorted());
    let s = "Grüße"; assert!(&s[..2] == "Gr" && &s[4..] == "\u{df}e" && s[..].len() == 7);
}
