trait K<T> {} trait M { type A; } trait N: M where Self::A: Copy {} fn f<T: N>() {} fn main() {}
