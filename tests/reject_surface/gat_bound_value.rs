trait F { type O<T>: Copy; } struct V<T>(T); struct A; impl F for A { type O<T> = V<T>; } fn main() {}
