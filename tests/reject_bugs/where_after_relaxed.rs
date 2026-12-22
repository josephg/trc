trait A {} fn f<T, U: A>(t: &T, u: U) where T: ?Sized + A, U: A {} impl A for i32 {} fn main() { f(&1u8, 2); }
