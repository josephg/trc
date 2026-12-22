// rustc: error[E0277]: the trait bound `W<u32>: Clone` is not satisfied
struct W<T>(T); impl Clone for W<u8> { fn clone(&self) -> Self { W(self.0 + 1) } } fn d<T: Clone>(x: &T) -> T { x.clone() } fn main() { d(&W(1u32)); }
