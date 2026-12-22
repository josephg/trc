// rustc: error[E0282]: type annotations needed
struct P<T> { x: T } fn main() { let a: (i64, [_; 0]) = (3, []); }
