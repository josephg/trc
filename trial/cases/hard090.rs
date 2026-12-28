use lab::*; struct S(u8); enum E { A(u8, char) }
fn main() { let f = S; let g: fn(u8, char) -> E = E::A; let E::A(n, c) = g(3, 'x'); show!(f(1).0, n, c); let o = Some(4).map(S); show!(o.unwrap().0); }
