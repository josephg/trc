// rustc: error[E0308]: `else` clause of `let...else` does not diverge
enum Option<T> { None, Some(T) } use Option::*; fn f(o: Option<i64>) -> i64 { let Some(x) = o else { 5 }; x } fn main() { f(None); }
