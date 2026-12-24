// Before 2021 `Trait::<A>::f`, where the trait has no `f`, is that of `dyn Trait<A>`.
//@ main.rs:; --edition 2018
#![allow(bare_trait_objects)]
use std::borrow::Borrow;
mod m { pub trait G<T> { fn g(&self) -> T; } impl G<u8> for u16 { fn g(&self) -> u8 { *self as u8 } } }
impl m::G<u8> { fn own() -> u8 { 9 } }
struct M<T>(T); impl<T> AsRef<T> for M<T> { fn as_ref(&self) -> &T { &self.0 } }
fn main() {
    let v = M(42u8);
    let _ = AsRef::<u8>::borrow(&v);
    let r: &dyn AsRef<u8> = AsRef::<u8>::borrow(&v); println!("{}", r.as_ref());
    println!("{} {}", m::G::<u8>::own(), m::G::<u8>::g(&3u16));
    println!("{}", AsRef::<u8>::as_ref(&v));
}
//@ expected
42
9 3
42
