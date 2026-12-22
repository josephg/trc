// E0616: a private field that holds a fn
mod a { pub struct S { f: fn() -> i32 } fn one() -> i32 { 1 } pub fn s() -> S { S { f: one } } }
fn main() {
    let s = a::s();
    (s.f)(); //~
}
