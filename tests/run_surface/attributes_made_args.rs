// Attributes on arguments and elements that a macro passes on, and two `#[inline]` on one fn, of which the first counts.
#![allow(warnings)]
macro_rules! list { ($($e:expr),* $(,)?) => { [$($e),*] } }
macro_rules! call { ($f:ident, $($e:expr),*) => { $f($($e),*) } }
fn add(a: u8, b: u8) -> u8 { a + b }
#[inline]
#[inline(never)]
fn twice(a: u32) -> u32 { a * 2 }
fn main() {
    let v = vec![#[allow(unused)] 4, #[allow(unused)] 5];
    let l = list![#[allow(unused)] 1, 2];
    assert_eq!((v.len(), v[1], l[0] + l[1]), (2, 5, 3));
    assert_eq!(call!(add, #[allow(unused)] 1, 2), 3);
    assert_eq!(twice(4), 8);
}
