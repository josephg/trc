trait M { type A; } trait N where Self: M, Self::A: Copy {} fn f<T: N>() {} fn main() {}
