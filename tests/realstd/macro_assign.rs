// The left side of an assignment that a macro makes, whole or in part, is a pattern like any other. Found by cratefuzz.
macro_rules! same { ($e:expr) => { $e } }
macro_rules! again { ($e:expr) => { same!($e) } }
macro_rules! tokens { ($($t:tt)*) => { $($t)* } }
macro_rules! paren { ($e:expr) => { ($e) } }
macro_rules! fields { ($($t:tt)*) => { S { $($t)* } } }
macro_rules! by_path { ($e:expr) => { crate::same!($e) } }
use same;
macro_rules! at { ($p:expr, $i:expr) => { to($p, $i) } }
fn to(p: &mut [i32; 3], i: usize) -> &mut i32 { &mut p[i] }
mod m { pub struct U; pub static mut T: i32 = 0; }
struct U;
struct S { a: i32, b: i32 }
struct G<T>(T);
struct D(i32);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn main() {
    let (mut a, mut b);
    (same!(a), b) = (1, 2); println!("{a} {b}");
    same!((a, b)) = (3, 4); println!("{a} {b}");
    again!((a, _)) = (5, 6); println!("{a} {b}");
    by_path!((a, _)) = (5, 6); crate::same!((_, a)) = (7, a); by_path!(m::U) = m::U;
    tokens!((_, b)) = (7, 8); println!("{a} {b}");
    (paren!((a, _)), b) = ((9, 10), 11); println!("{a} {b}");
    fields!(a, ..) = S { a: 12, b: 13 }; println!("{a} {b}");
    fields!(a: b, b: a) = S { a: 14, b: 15 }; println!("{a} {b}");
    tokens!(_) = 1;
    same!(U) = U;
    again!(m::U) = m::U;
    G(same!(m::U)) = G(again!(m::U));
    (same!(U), a) = (U, 16); println!("{a}");
    let mut l = [1, 2, 3];
    [same!(l[0]), _, same!((l[2]))] = [4, 5, 6]; println!("{l:?}");
    unsafe { same!(m::T) = 17; let t = m::T; println!("{t}"); }
    *at!(&mut l, 1) = 7; *same!(&mut l[0]) = 8; *paren!(&mut l[2]) = 9; println!("{l:?}");
    let (mut x, mut y) = (D(1), D(2));
    same!((x, y)) = (D(3), D(4)); println!("set");
    (again!(y), same!(x)) = (x, y); println!("{} {}", x.0, y.0);
}
