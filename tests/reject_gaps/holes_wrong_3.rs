// rustc: error[E0308]: mismatched types
struct P<T> { x: T } struct Q<T> { x: T } fn main() { let a: P<_> = Q { x: 3 }; }
