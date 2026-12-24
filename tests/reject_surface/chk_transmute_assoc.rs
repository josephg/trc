trait T { type A; type B; }
fn f<X: T>(x: X::A) -> X::B { unsafe { std::mem::transmute(x) } }
fn main() {}
