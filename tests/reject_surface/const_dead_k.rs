fn f<T>() { while false { const { panic!() } } } fn main() { f::<i32>(); }
