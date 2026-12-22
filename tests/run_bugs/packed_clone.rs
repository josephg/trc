struct A(u64); impl Copy for A {} impl Clone for A { fn clone(&self) -> A { assert!(self as *const A as usize % 8 == 0); A(self.0 + 1) } }
#[derive(Clone)] #[repr(packed)] struct P(u8, A);
#[derive(Clone)] #[repr(packed)] struct G<T>(u8, T);
#[derive(Clone, Copy)] #[repr(packed)] struct C(u8, A);
#[derive(Clone, Copy)] #[repr(packed)] struct H<T>(u8, T);
fn main() { let m = ([0u64; 0], P(1, A(2)), G(1, A(3)), C(1, A(4)), H(1, A(5)));
  let (a, b, c, d) = (m.1.clone(), m.2.clone(), m.3.clone(), m.4.clone()); let (a, b, c, d) = ({ a.1 }.0, { b.1 }.0, { c.1 }.0, { d.1 }.0);
  assert!(a == 3); assert!(b == 4); assert!(c == 4); assert!(d == 6); }
