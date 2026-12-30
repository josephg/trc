#![feature(f16)]
trait Float { type Int; fn to_bits(self) -> Self::Int; }
macro_rules! m { ($($t:ident $i:ident)*) => { $( impl Float for $t { type Int = $i; fn to_bits(self) -> Self::Int { self.to_bits() } } )* } }
m! { f16 u16 f32 u32 }
fn g<T: Float>(x: T) -> T::Int { x.to_bits() }
fn main() { println!("{:x} {:x}", g(1.5f16), g(1.5f32)); }
