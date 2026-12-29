// Alternatives within alternatives, with names on both sides of them, and with guards.
mod or1 {
#[inline(never)] fn f(t: ((i64, i64), i64)) -> i64 { match t { ((x, 2) | (2, x), y) => x * 10 + y, (_, x @ y) => x * 100 + y } }
pub fn main() { println!("{} {} {}", f(((3, 2), 1)), f(((2, 5), 1)), f(((7, 8), 1))); }
}
mod or2 {
#[inline(never)] fn f(t: ((i64, i64), i64)) -> i64 { match t { ((x, 2) | (2, x), y) | (_, x @ y) => x * 10 + y } }
pub fn main() { println!("{} {} {}", f(((3, 2), 1)), f(((2, 5), 1)), f(((7, 8), 1))); }
}
mod or3 {
#[inline(never)] fn f(t: ((i64, i64), (i64, i64))) -> i64 { match t { ((x, 1) | (_, x), (y, _)) if x > 1 => x * 10 + y, _ => 0 } }
pub fn main() { println!("{} {} {}", f(((3, 1), (1, 2))), f(((2, 5), (1, 3))), f(((7, 8), (3, 4)))); }
}
mod or4 {
#[inline(never)] fn f(t: ((i64, i64), (i64, i64))) -> i64 { match t { ((x, _) | (_, x), (y, _) | (_, y)) if x * 10 + y == 24 => x * 10 + y, _ => 0 } }
pub fn main() { println!("{} {}", f(((1, 2), (3, 4))), f(((2, 5), (4, 3)))); }
}
mod or5 {
#[inline(never)] fn f(t: ((i64, i64), (i64, i64))) -> i64 { let ((x, _), (y, _) | (_, y)) = t; let ((a, 1) | (_, a), _) = t; x * 10 + y + a * 100 }
pub fn main() { println!("{} {}", f(((1, 2), (3, 4))), f(((2, 5), (4, 3)))); }
}
mod or6 {
struct D(i32); impl Drop for D { fn drop(&mut self) { print!("~{} ", self.0); } }
fn a(p: bool) { let x = [(p, D(1), D(2)), (p, D(3), D(4))]; let [(true, _a, _) | (false, _, _a), ..] = x; print!("- "); }
fn b(p: bool) { let x = ((p, D(1), D(2)), D(3)); let ((true, _a, _) | (false, _, _a), ..) = x; print!("- "); }
fn c(p: bool) { let x = (p, D(1), D(2)); match x { (true, _a, _) | (false, _, _a) => print!("- ") } }
pub fn main() { a(true); println!(); a(false); println!(); b(true); println!(); b(false); println!(); c(true); println!(); c(false); println!(); }
}
mod or7 {
macro_rules! t { ($($t:tt)*) => { println!("{:?}", $($t)*) } }
pub fn main() { let a = [1, 2]; t!(match (a, 5) { ([x, 1] | [1, x], z) => x + z, _ => 0 }); t!(match Some((1, 2)) { Some((3, y) | (1, y)) => y, _ => 0 }); }
}
mod or8 {
pub fn main() { match ((2i64, 3i64), 1i64) { ((x, 2) | (2, x), y) | (_, x @ y) => println!("{}", x * 10 + y) }
  match ((1i64, 2i64), (3i64, 4i64)) { ((x, _) | (_, x), (y, _) | (_, y)) if x * 10 + y == 24 => println!("{x} {y}"), _ => println!("no") }
  match (2i64, 3i64) { (x, 2) | (2, x) => println!("{}", x), _ => {} }
  match (2i64, 3i64) { (x, 3) => println!("{}", x), _ => {} } }
}
fn main() { or1::main(); or2::main(); or3::main(); or4::main(); or5::main(); or6::main(); or7::main(); or8::main(); }
