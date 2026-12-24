// `{ N }` as a constant argument, where macros around the parameter make nothing.
macro_rules! empty { () => {}; }
macro_rules! arg { () => { N }; }
macro_rules! call { ($n:ident) => { $n!() }; }
struct A<const N: usize>;
impl<const N: usize> A<N> { const LEN: usize = N; }
fn len<const N: usize>(_: A<N>) -> usize { A::<N>::LEN }
fn one<const N: usize>() -> [u8; { empty! {} N }] { [1; N] }
fn two<const N: usize>() -> [u8; { empty! {} arg! {} empty! {} }] { [2; N] }
fn three<const N: usize>() -> A<{ call! { empty } arg! {} }> { A }
fn four<const N: usize>() -> A<{ arg! {} call! { empty } }> { A }
fn main() { println!("{} {} {} {}", one::<3>().len(), two::<4>().len(), len(three::<5>()), len(four::<6>())); }
