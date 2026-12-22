fn f<const N: usize>() { const { assert!(N > 2) } } fn main() { f::<2>(); }
