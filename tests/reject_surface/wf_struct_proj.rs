trait G { type V; } struct S<T>(<T as G>::V); fn main() {}
