fn f<T>() { const { assert!(core::mem::size_of::<T>() == 1) } } fn main() { f::<u16>(); }
