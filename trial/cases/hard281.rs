use lab::*; struct B<T> { v: T } impl<T: Copy + Add<Output = T>> B<T> { fn dbl(&self) -> T { self.v + self.v } fn with<U>(self, f: impl Fn(T) -> U) -> B<U> { B { v: f(self.v) } } }
fn main() { let b = B { v: 3 }; let c = b.with(|x| x * 2).with(|x| (x, x + 1)); let _: (i64, i64) = c.v; show!(c.v.0, c.v.1); show!(B { v: 4u8 }.dbl()); }
