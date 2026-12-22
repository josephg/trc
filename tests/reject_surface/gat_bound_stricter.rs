trait F { type O<T>; } struct A; impl F for A { type O<T: Copy> = T; } fn main() {}
