// E0449: `pub` on an impl
struct S;
pub impl S { fn f(&self) {} } //~
fn main() { S.f(); }
