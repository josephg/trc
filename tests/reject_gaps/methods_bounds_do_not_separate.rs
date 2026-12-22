// rustc: error[E0592]: duplicate definitions with name `f`
trait A {} trait B {} struct P<T>(T); impl<T: A> P<T> { fn f(&self) -> i64 { 1 } } impl<T: B> P<T> { fn f(&self) -> i64 { 2 } } fn main() { }
