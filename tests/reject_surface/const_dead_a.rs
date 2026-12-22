fn f<T>() { if false { const { panic!() } } } fn main() { f::<i32>(); }
