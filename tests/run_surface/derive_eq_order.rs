// `derive(PartialEq)` compares fields first whose type is a number by its name, then the others, each in the order of declaration.
struct A(u32);
impl PartialEq for A { fn eq(&self, o: &A) -> bool { print!("a "); self.0 == o.0 } }
#[derive(PartialEq)] struct S { a: A, x: u8, b: A, pub y: bool }
#[derive(PartialEq)] enum E { P(A, u8, A), #[cfg(any())] N(u8), Q { #[cfg(any())] n: u8, a: A, c: char } }
type U = u8;
#[derive(PartialEq)] struct Names<'a, T>(A, T, U, core::primitive::u8, f32, *const u8, usize, &'a &'a mut i64, ());
#[derive(PartialEq)] struct R<'a>(A, &'a &'a mut i64);
mod shadow {
    #[allow(non_camel_case_types)] pub struct u16(pub u32);
    impl PartialEq for u16 { fn eq(&self, o: &u16) -> bool { print!("u16 "); self.0 == o.0 } }
    #[derive(PartialEq)] pub struct W(pub super::A, pub(crate) u16);
}
macro_rules! m { ($v:vis $n:ident $t:ty, $u:ty) => { #[derive(PartialEq)] $v struct $n($v A, $v $t, $u); } }
m!(pub M &'static u8, Option<u8>);
#[derive(PartialEq, PartialOrd)] struct O(Po, u8);
struct Po;
impl PartialEq for Po { fn eq(&self, _: &Po) -> bool { print!("p "); true } }
impl PartialOrd for Po { fn partial_cmp(&self, _: &Po) -> Option<std::cmp::Ordering> { print!("po "); Some(std::cmp::Ordering::Equal) } }
fn main() {
    let s = |x, y| S { a: A(1), x, b: A(1), y };
    println!("{} {} {}", s(1, true) == s(2, true), s(1, true) == s(1, false), s(1, true) == s(1, true));
    println!("{} {}", E::P(A(1), 1, A(1)) == E::P(A(1), 2, A(1)), E::P(A(1), 1, A(1)) == E::P(A(1), 1, A(2)));
    println!("{} {}", E::Q { a: A(1), c: 'a' } == E::Q { a: A(1), c: 'b' }, E::Q { a: A(1), c: 'a' } == E::P(A(1), 1, A(1)));
    let (mut p, mut q) = (1i64, 2i64);
    let (p, q) = (&mut p, &mut q);
    println!("{}", R(A(1), &p) == R(A(1), &q));
    let n = std::ptr::null();
    let b = Names(A(1), 1u8, 1, 1, 1.0, n, 1, &p, ());
    println!("{}", b == Names(A(1), 2u8, 1, 1, 1.0, n, 1, &p, ()));
    println!("{}", b == Names(A(1), 1u8, 2, 1, 1.0, n, 1, &p, ()));
    println!("{}", b == Names(A(1), 1u8, 1, 2, 1.0, n, 1, &p, ()));
    println!("{}", b == Names(A(1), 1u8, 1, 1, 2.0, n, 1, &p, ()));
    println!("{}", b == Names(A(1), 1u8, 1, 1, 1.0, &1, 1, &p, ()));
    println!("{}", b == Names(A(1), 1u8, 1, 1, 1.0, n, 2, &p, ()));
    println!("{}", shadow::W(A(1), shadow::u16(1)) == shadow::W(A(1), shadow::u16(2)));
    println!("{} {}", M(A(1), &1, None) == M(A(1), &2, None), M(A(1), &1, None) == M(A(1), &1, Some(1)));
    println!("{} {}", O(Po, 1) < O(Po, 2), O(Po, 1) == O(Po, 2));
}
