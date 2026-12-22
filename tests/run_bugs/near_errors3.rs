// Types that hold themselves only behind pointers, orders and names of lifetimes, | where it may be.
struct F<T: 'static>(Option<&'static F<T>>, T); struct G<T: 'static>(H<&'static G<T>>, T); struct H<T>(T); struct P<T>(*const P<T>, fn(P<T>) -> P<T>, T);
enum E { A, B } use E::*; fn or((A | B): E) {}
#[derive(Debug)] struct S1<T: 'static>(T, &'static [T], Option<[T; 2]>, fn(u8)); #[derive(Debug, Clone, Copy, PartialEq)] struct S2(u8);
fn f<'a: 'a, 'b: 'a + 'a, T: 'a + 'b, const N: usize>(x: &'a T, y: &'b [u8; N]) {} struct W<'a>(&'a u8); fn g<'a>(_: W<'_>, _: W<'a>, _: for<'x> fn(&'x u8) -> &'x u8) {} fn main() { or(A); or(B); let (A | B) = A; let (| _x) = 1; f::<u8, 1>(&1, &[1]); }
