trait A {} fn f<T: ?Sized, U: A>(t: &T, u: U) {} fn main() { f(&1, 2); }
