// rustc: error[E0277]: the trait bound `D: Copy` is not satisfied
struct D(i64); impl Clone for D { fn clone(&self) -> D { D(1) } } fn cp<T: Copy>(x: T) { } fn main() { cp(D(1)); }
