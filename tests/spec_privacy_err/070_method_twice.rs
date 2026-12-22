// E0592: one method in two modules: private ones clash as well
struct S;
mod a { impl super::S { fn m(&self) {} } } //~
mod b { impl super::S { fn m(&self) {} } } //~
fn main() { let _s = S; }
