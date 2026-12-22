trait H { type I: Iterator<Item: Copy>; } struct N; impl H for N { type I = std::array::IntoIter<N, 1>; } fn main() {}
