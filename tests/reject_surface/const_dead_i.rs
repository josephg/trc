fn f<T>() { if true { return } else { const { panic!() } } } fn main() { f::<i32>(); }
