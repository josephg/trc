// `const fn`s of core, as in the real one.
use std::cmp::Ordering;
const O: Option<u32> = Some(3); const Z: Option<u32> = None; const R: Result<u8, i8> = Ok(4); const E: Result<u8, i8> = Err(-4);
const A: (bool, bool, u32, u32) = (O.is_some(), Z.is_none(), O.unwrap(), O.expect("x"));
const B: u32 = match O.as_ref() { Some(x) => *x, None => 0 } + W(O).copied2();
struct W(Option<u32>); impl W { const fn copied2(&self) -> u32 { 1 } }
const fn take() -> (u32, bool, u32) { let mut o = Some(5); if let Some(x) = o.as_mut() { *x += 1; } let old = match o.replace(9) { Some(x) => x, None => 0 }; let t = o.take().unwrap(); (old, o.is_none(), t) }
const T: (u32, bool, u32) = take();
const C: (bool, bool) = (R.is_ok(), E.is_err());
const D: u8 = match R.as_ref() { Ok(x) => *x, Err(_) => 0 };
const G: Ordering = Ordering::Less.reverse().then(Ordering::Less);
const H: [bool; 6] = [G.is_eq(), G.is_ne(), G.is_lt(), G.is_gt(), G.is_le(), G.is_ge()];
const I: std::ops::RangeInclusive<u8> = std::ops::RangeInclusive::new(3, 7);
const J: u8 = *I.start() + *I.end();
const K: u8 = match [4u8, 5, 6].first() { Some(x) => *x, None => 0 } * 10 + match [4u8, 5, 6].last() { Some(x) => *x, None => 0 };
const fn turn(mut a: [u8; 4]) -> [u8; 4] { a.reverse(); a.swap(0, 1); a }
const M: [u8; 4] = turn([1, 2, 3, 4]);
const N: (i32, i32) = ((-7i32).div_euclid(2), (-7i32).rem_euclid(2));
const P: (bool, char, u32) = ('a'.is_ascii_digit(), 'q'.to_ascii_uppercase(), match '7'.to_digit(10) { Some(x) => x, None => 0 });
const Q: usize = "a b".trim_ascii().as_bytes().len() + match std::str::from_utf8(&[65, 66]) { Ok(s) => s.len(), Err(_) => 0 };
fn main() {
    assert!(A == (true, true, 3, 3) && B == 4 && T == (6, true, 9) && C == (true, true) && D == 4 && G == Ordering::Greater);
    assert!(H == [false, true, false, true, false, true] && J == 10 && K == 46 && M == [3, 4, 2, 1] && N == (-4, 1) && P == (false, 'Q', 7) && Q == 5);
}
