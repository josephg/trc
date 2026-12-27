// options: -W unused
// What is noted in a body that is read several times, with other expansions each time.
#![warn(unused)]
use std::ops::{Add, Mul};
#[derive(Clone, Copy, Debug)]
struct V(i32, i32);
impl Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0 + o.0, self.1 + o.1) } }
impl Mul<i32> for V { type Output = V; fn mul(self, o: i32) -> V { V(self.0 * o, self.1 * o) } }
macro_rules! sum { ($a:expr, $b:expr) => {{ let unused = 1; #[allow(unused_variables)] let quiet = 2; $a + $b }}; }
macro_rules! many { ($($x:ident)*) => { $( let $x = 5; #[allow(unused_mut)] let mut z = 7; let mut y = z; if (y == 1) {} )* }; }
fn read_again() {
    many!(a b c d e f g h);
    let f = |x, y| sum!(x, y);
    println!("{:?}", f(V(1, 2), V(3, 4)));
    many!(i j k l m n o p);
    let g = |x| x * 3;
    println!("{:?}", g(V(1, 2)));
    many!(q r s t);
    let h = |x| { let once = x * 2; sum!(once, 1) };
    println!("{:?}", h(&3));
    many!(u v);
    let wide = |x| x + 1;
    println!("{}", wide(1u128));
}
fn other(x: u8) { many!(a b); let f = |x| sum!(x, x); f(V(1, 1)); }
fn main() { read_again(); other(1); }
