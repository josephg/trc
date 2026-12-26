pub type Op = u32; pub struct U<'a, const O: Op, V> { value: &'a mut V }
pub struct My<A, S = std::collections::hash_map::RandomState>(A, S); mod m { pub type Df = u8; } pub struct Dg<'a, W, I = m::Df>(&'a W, I); pub use m::Df;
pub trait Sb<R> { type O; } pub type Di<A, B> = <A as Sb<B>>::O; pub struct Ar<T, N>(T, N); pub type Sr<'a, T, U, N> = (&'a Ar<T, N>, &'a Ar<T, Di<U, N>>);
impl<'a, const O: Op, V> U<'a, O, V> { pub fn new(value: &'a mut V) -> Self { Self { value } } pub fn ne2<'b>(value: &'b mut V) -> Self where 'b: 'a { Self { value } } }
fn a<'n>(v: My<&'static str>) -> My<&'n str> { v }
fn c<'a, 'b>(d: &'a mut Dg<'b, u8>) -> &'a mut Dg<'b, u8> { d }
fn e<'a, T, U: Sb<N>, N>(x: Sr<'a, T, U, N>) -> &'a Ar<T, N> { let (p, _q) = x; p }
fn g<'a, V>(v: &'a mut V) -> U<'a, 3, V> { U::<3, V>::new(v) }
fn main() {}
