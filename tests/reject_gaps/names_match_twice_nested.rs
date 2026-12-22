// rustc: error[E0416]: identifier `x` is bound more than once in the same pattern
enum E { A(u8, (u8, u8)), B } fn main() { match E::B { E::A(x, (_, x)) => {} _ => {} } }
