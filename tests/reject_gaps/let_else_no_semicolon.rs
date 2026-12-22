// rustc: error: expected `;`, found `x`
enum Option<T> { None, Some(T) } use Option::*; fn f(o: Option<i64>) -> i64 { let Some(x) = o else { return 1 } x } fn main() { f(None); }
