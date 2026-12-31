#![allow(warnings)]
#[derive(Clone, Copy)] pub struct H { p: bool } impl H { pub const fn default() -> H { H { p: false } } pub const fn with_p(mut self, p: bool) -> H { self.p = p; self } }
pub enum Item<'a> { L(&'a [u8]), H(H), C(&'a [Item<'a>]) }
type St = &'static [Item<'static>];
macro_rules! fd { () => { const { &[Item::L(b"x"), Item::H({ H::default().with_p(true) }), Item::C(&[Item::H(H::default())])] as St } } }
pub enum Tf { R, C(St) } pub struct Cfg { t: Tf }
pub fn c() -> Cfg { Cfg { t: Tf::C(fd!()) } }
const F: &[Item] = fd!();
pub fn b(x: &(impl ?Sized)) {} pub fn d() { b(&fd!()); let f = fd!(); b(f) }
pub fn e() -> &'static H { const { &H::default().with_p(true) } }
pub fn wrong() -> &'static H { const { let h = H::default(); &h } }
fn main() {}
