trait K { const A: (); } impl<T> K for T { const A: () = panic!(); } fn f<T>() { if false { T::A } } fn main() { f::<i32>(); }
