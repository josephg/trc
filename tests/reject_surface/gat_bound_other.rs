trait F { type O<T: Copy>; type P<T>: Copy; } struct A; impl F for A { type O<T: Copy> = T; type P<T> = T; } fn main() {}
