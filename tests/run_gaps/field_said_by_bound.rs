// A field has the type of an impl, and a bound says that this is the parameter.
use std::cell::Cell;
thread_local! { static N: Cell<u32> = const { Cell::new(0) }; }
#[derive(Debug)]
pub struct D(u8);
impl Drop for D { fn drop(&mut self) { N.set(N.get() + 1); } }
trait Backend { type Layout; }
struct Back;
struct Two;
impl Backend for Back { type Layout = u32; }
impl Backend for Two { type Layout = (D, String); }
struct A { v: <Back as Backend>::Layout }
impl A { fn it<L>(self) -> L where Back: Backend<Layout = L> { self.v } }
struct B { v: <Two as Backend>::Layout, k: u8 }
impl B {
    fn it<L>(self) -> L where Two: Backend<Layout = L> { self.v }
    fn early<L>(self) -> Option<L> where Two: Backend<Layout = L> { if self.k > 1 { return None; } let l: L = self.v; Some(l) }
}
fn main() {
    let l: u32 = A { v: 7 }.it();
    println!("{l}");
    { let x: (D, String) = B { v: (D(1), "ab".into()), k: 1 }.it(); println!("{x:?} {}", N.get()); }
    println!("{} {}", B { v: (D(1), "ab".into()), k: 2 }.early().is_none(), N.get());
    println!("{} {}", B { v: (D(1), "ab".into()), k: 1 }.early().is_none(), N.get());
}
