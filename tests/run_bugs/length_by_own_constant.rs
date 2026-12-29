// A length among the fields names a constant of the type itself.
struct A { b: [u8; Self::N], n: usize }
impl A { const N: usize = 3; fn new() -> A { A { b: [7; A::N], n: Self::N } } }
struct B<const M: usize> { b: [u8; M] }
impl B<{ B::<0>::SIZE }> { fn sum(&self) -> usize { self.b.iter().map(|x| *x as usize).sum() } }
impl<const M: usize> B<M> { const SIZE: usize = 4; }
fn main() { let a = A::new(); println!("{:?} {} {}", a.b, a.n, B::<4> { b: [1, 2, 3, 4] }.sum()); }
