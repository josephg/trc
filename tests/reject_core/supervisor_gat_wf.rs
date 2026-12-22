struct P<T: Clone>(T); trait F { type O<T>; } struct X; impl F for X { type O<T> = P<T>; } fn main() {}
