// rustc: error: expected `{`, found keyword `return`
enum Option<T> { None, Some(T) } use Option::*; fn f(o: Option<i64>) -> i64 { let Some(x) = o else return 5; x } fn main() { f(None); }
