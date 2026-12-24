fn f<T: ?Sized>(x: &T) -> &usize { unsafe { std::mem::transmute(x) } } fn main() {}
