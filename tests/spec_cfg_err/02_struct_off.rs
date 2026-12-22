// E0425: a type that is off
#[cfg(any())] struct S;
fn f(_: S) {} //~
fn main() {}
