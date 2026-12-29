// `(a, b) = ..`: what runs when, and what may stand on the left.
#![allow(warnings)]
#[derive(Debug, Clone, Copy, PartialEq, Default)] struct U;
#[derive(Debug, Default)] struct S { x: i32, y: String }
#[derive(Debug)] struct T(i32, D);
#[derive(Debug)] enum E { V, W(i32) }
#[derive(Debug)] struct D(&'static str);
impl Drop for D { fn drop(&mut self) { print!("~{} ", self.0); } }
fn say(n: usize) -> usize { print!("say{n} "); n }
struct G([D; 2]);
fn main() {
    let (mut a, mut b) = (1, 2);
    (a, b) = (b, a); println!("{a} {b}");
    [a, b] = [b, a + b]; println!("{a} {b}");
    let mut v = [1, 2, 3, 4];
    (v[say(0)], v[say(1)]) = (say(7), say(8)); println!("{v:?}");
    [v[0], .., v[3]] = [v[3], v[0], v[1]]; println!("{v:?}");
    let mut s = S::default();
    S { x: s.x, y: s.y } = S { x: 5, y: "five".into() }; println!("{s:?}");
    let (x, y); S { x, y } = S { x: 6, y: "six".into() }; println!("{x} {y}");
    let z; S { y: z, .. } = S { x: 6, y: "seven".into() }; println!("{z}");
    let mut d = D("old"); T(_, d) = T(3, D("new")); println!("{d:?}");
    let mut e = D("e"); (d, e) = (e, d); println!("{d:?} {e:?}");
    (_, d) = (D("lost"), D("kept")); println!("| {d:?}");
    more::go(); U = U; (U, a) = (U, 1); () = println!("unit");
}
mod more {
    use super::*;
    trait Tr { type A; type G<T>; fn n() -> i32; }
    struct Q; struct P<T> { p: T, q: i32 }
    impl Tr for Q { type A = P<u8>; type G<T> = P<T>; fn n() -> i32 { let r = Self::A { p: 1, q: 2 }; let Self::A { p, q } = r; let g = Self::G::<u16> { p: 300, q: 1 }; p as i32 + q + g.p as i32 } }
    struct H; impl H { fn f<T: Has>() -> usize { T::Of::<u8>::K + <T::Of<u16> as K>::K } }
    trait K { const K: usize; } impl<T> K for Vec<T> { const K: usize = std::mem::size_of::<T>(); }
    trait Has { type Of<T>: K; } impl Has for () { type Of<T> = Vec<T>; }
    fn early(b: bool) -> P<i32> { if b || return P { p: 1, q: 2 } { } P { p: 3, q: 4 } }
    pub fn go() {
        println!("{} {} {} {}", Q::n(), H::f::<()>(), early(true).p, early(false).p);
        let [a, b]; [a, b] = Default::default(); let c: u8 = a; let d: u8 = b; println!("{c}{d}");
        let (mut i, mut j) = (0i64, 0i64); [i, j] = arr(3); println!("{i}{j}");
        let r = &(1, String::from("two")); let (m, n); (m, n) = (r.0, &r.1); println!("{} {}", m + 1, n);
    }
    fn arr<const N: usize>(x: i64) -> [i64; N] { [x; N] }
}
#[test] fn t() {}
mod call { #[allow(dead_code)] pub fn go() {} }
