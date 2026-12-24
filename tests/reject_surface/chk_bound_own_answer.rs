trait F { type A; }
fn f<T: F<A = <T as F>::A>>() {}
fn main() {}
