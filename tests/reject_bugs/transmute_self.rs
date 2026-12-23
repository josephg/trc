trait T { fn g(self) -> u32 where Self: Sized { unsafe { std::mem::transmute(self) } } } fn main() {}
