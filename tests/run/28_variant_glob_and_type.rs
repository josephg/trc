// A type declared here comes before a variant of the same name from a glob, where braces follow.
extern "C" { fn putchar(c: i32) -> i32; }
pub enum Set { Def, Named { b: i32 } }
#[derive(Clone, Copy)]
pub struct Def<T> { a: T }
use Set::*;
impl<T: Copy> Def<T> { fn new(a: T) -> Self { Def { a } } }
fn num(s: &Set) -> i32 { match s { Def => 1, Named { b } => *b } }
fn main() {
    let d = Def::new(65);
    let Def { a } = d;
    let n = Named { b: 7 };
    unsafe { putchar(a); putchar(48 + num(&n)); putchar(48 + num(&Def)); putchar(10); }
}
