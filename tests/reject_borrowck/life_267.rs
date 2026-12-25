// lifetimes
#![allow(warnings)]
struct Bounded<'a, 'b: 'static>(&'a u8, [&'b (); 0]);
fn f(input: &u8, n: Box<dyn FnOnce(&u8) -> Bounded<'static, '_>>) -> &'static u8 {
    n(input).0 //~ ERROR
}
fn main() {}
