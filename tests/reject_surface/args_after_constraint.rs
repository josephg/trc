trait T<A> { type I; }
fn f<W, X: T<I = (), W>>() {} //~ ERROR generic arguments must come before the first constraint
fn main() {}
