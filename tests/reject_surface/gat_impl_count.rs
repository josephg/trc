trait F { type O<T>; } struct A; impl F for A { type O<T, U> = u8; } fn main() {}
