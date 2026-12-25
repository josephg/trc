fn f<T>() {} fn g<T: ?Sized>() { let _ = f::<T>; } fn main() { g::<u8>(); }
