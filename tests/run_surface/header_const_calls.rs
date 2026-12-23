// Constants in impl headers whose fns need impls of this crate, among them later ones.
mod s { pub trait Sized: core::marker::Sized {} impl<T: core::marker::Sized> Sized for T {} pub const fn size_of<T: Sized + ?core::marker::Sized>() -> usize { core::mem::size_of::<T>() } }
use s::size_of; const fn h(n: &str) -> i128 { if n.len() <= size_of::<u128>() { n.as_bytes()[0] as i128 } else { -1 } }
trait Tr { const N: usize; } impl Tr for u8 { const N: usize = 3; }
trait HF<const ID: i128> { type T; fn g(&self) -> &Self::T; } struct A { x: u8, long: String }
impl HF<{ h("x") }> for A { type T = u8; fn g(&self) -> &u8 { &self.x } } impl HF<{ h("long") }> for A { type T = String; fn g(&self) -> &String { &self.long } }
fn main() { let a = A { x: 4, long: "ab".into() }; println!("{} {} {}", <A as HF<{ h("x") }>>::g(&a), <A as HF<{ h("lo") }>>::g(&a), <u8 as Tr>::N); }
