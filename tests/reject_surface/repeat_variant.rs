struct S; enum E { A(S), B } fn main() { let _a = [E::B; 2]; let _b = E::A(S); }
