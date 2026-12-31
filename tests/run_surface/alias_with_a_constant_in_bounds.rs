// A constant in an alias needs the impls, one of which names the alias: that one is read later.
use std::mem;
pub struct U<const N: usize>; pub struct U256; pub struct True;
pub trait Pow<R> { type Output; } impl<const N: usize> Pow<U<N>> for U256 { type Output = [u8; N]; }
pub trait IsLess<R> { type Output; } impl IsLess<[u8; 8]> for u8 { type Output = True; }
type M = <U256 as Pow<U<{ mem::size_of::<usize>() }>>>::Output;
trait W: IsLess<M, Output = True> { fn w(&self) -> u8 { 1 } }
impl<N> W for N where N: IsLess<M, Output = True> {}
unsafe trait AL { type A<T>; } struct UI<N, B>(N, B); struct B0;
unsafe impl<N: AL> AL for UI<N, B0> where Self: W { type A<T> = (T, N::A<T>); }
fn main() { println!("{}", 5u8.w()); }
