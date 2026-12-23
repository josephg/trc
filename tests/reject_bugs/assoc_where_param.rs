trait T { type B; } impl<X> T for (X,) { type B = u8 where X: Copy; } fn main() {}
