trait G { type V; } enum S<T> { A(<T as G>::V), B(T) } fn main() {}
