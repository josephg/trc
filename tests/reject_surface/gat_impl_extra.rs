trait F { type O; } struct A; impl F for A { type O<T> = u8; } fn main() {}
