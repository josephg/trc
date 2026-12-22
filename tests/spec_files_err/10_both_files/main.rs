// E0761: both x.rs and x/mod.rs
fn f() {}
mod x; //~
fn main() { f(); }
