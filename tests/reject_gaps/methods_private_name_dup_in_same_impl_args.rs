// rustc: error[E0592]: duplicate definitions with name `f`
struct P<T>(T); impl P<u8> { fn f(&self) -> i64 { 1 } } impl P<u8> { fn f(&self) -> i64 { 2 } } fn main() { }
