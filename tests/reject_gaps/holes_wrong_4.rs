// rustc: error[E0107]: struct takes 1 generic argument but 2 generic arguments were supplied
struct P<T> { x: T } fn main() { let a: P<_, _> = P { x: 3 }; }
