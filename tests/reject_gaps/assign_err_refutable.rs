// rustc: error[E0005]: refutable pattern in assignment
enum E { A(u8), B } fn main() { let mut a = 1; E::A(a) = E::A(2); }
