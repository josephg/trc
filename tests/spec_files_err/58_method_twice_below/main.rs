// E0592: the file comes after the first impl
struct S;
impl S { fn f(&self) {} } //~
mod a;
fn main() { S.f(); }
