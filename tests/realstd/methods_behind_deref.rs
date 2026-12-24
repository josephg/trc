// Methods in impls for other arguments of a type hide nothing: neither those behind Deref nor those of traits.
use std::ops::Deref;
trait I { fn i(&self) -> u8 { 9 } } impl I for G<u32> {} trait K { fn k(&self) -> u8 { 8 } } impl K for u64 {}
struct G<T>(In<T>); struct In<T>(T);
impl G<u8> { fn i(&self) -> u8 { 1 } fn k(&self) -> u8 { 5 } } impl In<u16> { fn i(&self) -> u8 { 2 } fn k(&self) -> u8 { 6 } }
impl<A, B> G<(A, B)> { fn z(self) -> A { self.0 .0 .0 } } impl In<u8> { fn z(&self) -> u8 { 4 } }
impl<T> Deref for G<T> { type Target = In<T>; fn deref(&self) -> &In<T> { &self.0 } }
impl<T> Deref for In<T> { type Target = T; fn deref(&self) -> &T { &self.0 } }
fn main() {
    println!("{} {} {}", G(In(1u8)).i(), G(In(1u16)).i(), G(In(1u32)).i());
    println!("{} {} {}", G(In(1u8)).k(), G(In(1u16)).k(), G(In(1u64)).k());
    println!("{} {}", G(In(("a", 'b'))).z(), G(In(1u8)).z());
    let r = &G(In(3u16)); println!("{} {}", r.i(), (&&r).k());
}
