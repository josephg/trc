enum E { A, B } fn main() { let e = E::B { ..E::A }; }
