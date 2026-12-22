// rustc: error[E0425]: cannot find value `x` in this scope
enum Option<T> { None, Some(T) } use Option::*; fn f(o: Option<i64>) -> i64 { let Some(x) = o else { return x; }; x } fn main() { f(None); }
