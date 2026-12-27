// The length of `[x; n]` may name a constant of a generic `Self`, unless its value depends on a parameter.
struct P<T>(T);
impl<T> P<T> { const LEN: usize = 4; fn f(&self) -> usize { let a = [9; Self::LEN]; a.len() } }
fn main() { println!("{}", P(1u8).f()); }
