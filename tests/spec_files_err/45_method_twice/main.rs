// E0592: one method in two impls in two files
mod a;
struct S;
impl S { fn f(&self) {} }
fn main() { S.f(); }
