extern "C" { fn foo<T>(); } fn main() { unsafe { foo::<i32>() } }
