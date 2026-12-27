// A `let` keeps the operand of a `&` only if that is all of its value or a part of it: with an operator or a method
// behind it, it is an operand, and ends with the statement.
use std::ops::{Mul, Not};
struct N(i32);
impl N {
    fn itself(&self) -> &N {
        self
    }
}
impl<'a> Mul<&'a N> for &'a N {
    type Output = &'a N;
    fn mul(self, other: &'a N) -> &'a N {
        if self.0 > 1 { self } else { other }
    }
}
impl<'a> Not for &'a N {
    type Output = &'a N;
    fn not(self) -> &'a N {
        self
    }
}
fn made() -> N {
    N(1)
}
fn left(n: &N) -> i32 {
    let r = &made() * n; //~ ERROR temporary value dropped while borrowed
    r.0
}
fn right(n: &N) -> i32 {
    let r = n * &made(); //~ ERROR temporary value dropped while borrowed
    r.0
}
fn in_parentheses(n: &N) -> i32 {
    let r = (&made() * n, 1); //~ ERROR temporary value dropped while borrowed
    r.0.0
}
fn block(n: &N) -> i32 {
    let r = { &made() } * n; //~ ERROR temporary value dropped while borrowed
    r.0
}
fn sign() -> i32 {
    let r = !&made(); //~ ERROR temporary value dropped while borrowed
    r.0
}
fn receiver() -> i32 {
    let r = (&made()).itself(); //~ ERROR temporary value dropped while borrowed
    r.0
}
// The same where something has to be dropped.
fn with_drop(n: &N, _s: String) -> i32 {
    let r = (&made() * n); //~ ERROR temporary value dropped while borrowed
    r.0
}
fn main() {
    // These are kept.
    let a = &made();
    let b = (&made(), [&made()]);
    let c = { &made() };
    let d = &(&made()).0;
    let e = &*&made();
    println!("{} {} {} {} {}", a.0, b.0.0, c.0, d, e.0);
}
