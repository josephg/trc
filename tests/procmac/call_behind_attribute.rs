//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_attribute]
pub fn pin(_: TokenStream, i: TokenStream) -> TokenStream { let mut i = i; i.extend("const _: () = { trait X {} };".parse::<TokenStream>().unwrap()); i }
//@ main.rs: m
// The call of a macro that makes items right behind an item with an attribute, in a body.
macro_rules! not_all { ($x:ty: $($t:path),+) => { const _: fn() = || { trait Amb<A> { fn some_item() {} } impl<T: ?Sized> Amb<()> for T {} #[allow(dead_code)] struct Invalid; impl<T: ?Sized $(+ $t)+> Amb<Invalid> for T {} let _ = <$x as Amb<_>>::some_item; }; } }
macro_rules! not_unpin { ($ty:ty) => { not_all!($ty: Unpin); } }
use m::pin;
fn main() {
    #[pin] struct No { _f: std::marker::PhantomPinned }
    not_unpin!(No);
    println!("ok");
}
