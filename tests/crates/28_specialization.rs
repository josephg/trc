// Specialization across crates: an impl of the first crate specialized by the second and used in the third, which does not have the feature.
//@ a.rs
#![feature(min_specialization)]
pub trait Name { fn name(&self) -> u32; fn more(&self) -> u32 { 5 } }
impl<T> Name for T { default fn name(&self) -> u32 { 1 } default fn more(&self) -> u32 { self.name() + 6 } }
impl<T: Copy> Name for [T] { fn name(&self) -> u32 { self.len() as u32 } }
pub fn ask<T>(t: T) -> u32 { t.name() * 100 + t.more() }
//@ b.rs: a
#![feature(min_specialization)]
use a::Name;
pub struct B(pub u32); pub struct G<T>(pub T);
macro_rules! imp { ($t:ty, $($i:item)*) => { impl a::Name for $t { $($i)* } } }
imp! { B, fn name(&self) -> u32 { self.0 } }
macro_rules! dflt { ($t:ident) => { impl<T> Name for $t<T> { default fn name(&self) -> u32 { 20 + self.0.name() } } } }
dflt!(G);
impl Name for G<u8> { fn name(&self) -> u32 { 40 } }
//@ main.rs: a b io
use a::{ask, Name};
struct C;
fn main() {
    assert!(ask(C) == 107 && ask(b::B(2)) == 208 && ask(b::G(1u16)) == 2127);
    assert!(ask(b::G(1u8)) == 4046 && ask(b::G(b::G(1u8))) == 6066);
    assert!([1u8, 2, 3][..].name() == 3 && [1u8, 2, 3].name() == 1 && b::G(b::B(3)).more() == 29);
    io::s("ok\n");
}
//@ expected
ok
