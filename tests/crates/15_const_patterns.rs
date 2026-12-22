//@ a.rs
#[derive(PartialEq, Clone, Copy)] pub enum E { A, B(i32), C { x: u8 } }
#[derive(PartialEq, Clone, Copy)] pub struct P { pub x: i32, y: u8 }
pub const ZERO: P = P { x: 0, y: 0 };
pub const B5: E = E::B(5);
pub const S: &str = "abc";
pub const L: [u8; 2] = [1, 2];
pub const LO: i32 = 10;
pub trait Lim { const MAX: u8; }
impl Lim for u8 { const MAX: u8 = 200; }
impl P { pub const ONE: P = P { x: 1, y: 1 }; pub fn new(x: i32, y: u8) -> P { P { x, y } } }
#[macro_export] macro_rules! is_b5 { ($e:expr) => { match $e { $crate::B5 => 1, $crate::E::C { x: 1..=9 } => 2, _ => 0 } } }
pub fn kind<T>(x: Option<T>) -> i32 { match x { Some(_) => 1, None => 0 } }
//@ main.rs: a io
use a::{Lim, E, P};
fn p(x: P) -> i64 { match x { a::ZERO => 0, P::ONE => 1, P { x: ..=-1, .. } => 2, P { x, .. } => x as i64 } }
fn n(x: i32) -> i64 { match x { a::LO => 0, i32::MIN..a::LO => 1, _ => 2 } }
fn main() {
    io::n(p(P::new(0, 0))); io::n(p(P::new(1, 1))); io::n(p(P::new(-3, 1))); io::n(p(P::new(7, 1)));
    io::n(n(10)); io::n(n(9)); io::n(n(11));
    io::n(match "abc" { a::S => 1, _ => 0 }); io::n(match &[1u8, 2] { &a::L => 1, [_, b] => *b as i64 }); io::n(match [1u8, 3] { a::L => 1, [_, b] => b as i64 });
    io::n(match 200u8 { <u8 as Lim>::MAX => 1, _ => 0 });
    io::n(a::is_b5!(E::B(5)) as i64); io::n(a::is_b5!(E::B(6)) as i64); io::n(a::is_b5!(E::C { x: 3 }) as i64); io::n(a::is_b5!(E::A) as i64);
    io::n(a::kind(Some(E::A)) as i64); io::n(match Some(3) { Some(1..) => 1, Some(..=0) | None => 0 });
}
//@ expected
0
1
2
7
0
1
2
1
1
3
1
1
0
2
0
1
1
