// E0583: there is no x.rs
fn f() {}
mod x; //~
fn main() { f(); }
