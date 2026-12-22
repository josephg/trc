// E0307
fn num(n: usize) { let _ = n; }
struct S; struct P<T>(T); impl S { fn f(self: P<Self>) {} } fn main() {}
