use lab::*; fn cl<A, B>(f: impl Fn(A) -> B, a: A) -> B { f(a) }
fn main() { show!(cl(|s| s.len(), "abc")); }
