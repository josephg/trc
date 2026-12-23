// A `const fn` that calls its parameter: that is a move, so nothing is dropped.
#![feature(const_trait_impl)]
const fn call<T: [const] FnOnce(i32) -> i32>(f: T) -> i32 { f(4) }
const trait Tr { fn a(self) -> i32; }
const impl Tr for i32 { fn a(self) -> i32 { self * 2 } }
const fn inc(x: i32) -> i32 { x + 1 }
const X: (i32, i32) = (call(inc), call(Tr::a));
fn main() { println!("{X:?} {}", call(inc)); }
