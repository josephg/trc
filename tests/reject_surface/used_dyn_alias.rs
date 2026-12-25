trait Base { type A; fn f() -> u8; }
type Not = dyn Base<A = u8>;
fn g(_: &Not) {} //~ ERROR
fn main() {}
