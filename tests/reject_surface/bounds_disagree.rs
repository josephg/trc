trait C<T> { type O; fn c(&self, t: T) -> Self::O; }
fn h<T: C<u8, O = i64> + C<u16, O = i32>>(t: T) -> i64 { let x = t.c(Default::default()); x.abs() }
fn main() {}
