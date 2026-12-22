trait F { type O<T>: Copy; } struct A; impl F for A { type O<T> = (T, u8); } fn main() {}
