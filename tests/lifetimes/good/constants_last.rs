// What a `const { .. }` lends lasts for ever, and so does a constant whose type is told only behind the `&`.
#![allow(warnings)]
mod constblock {
    #[derive(Clone, Copy)] pub struct H { p: bool } impl H { pub const fn default() -> H { H { p: false } } pub const fn with_p(mut self, p: bool) -> H { self.p = p; self } }
    pub enum Item<'a> { L(&'a [u8]), H(H), C(&'a [Item<'a>]) }
    type St = &'static [Item<'static>];
    macro_rules! fd { () => { const { &[Item::L(b"x"), Item::H({ H::default().with_p(true) }), Item::C(&[Item::H(H::default())])] as St } } }
    pub enum Tf { R, C(St) } pub struct Cfg { t: Tf }
    pub fn c() -> Cfg { Cfg { t: Tf::C(fd!()) } }
    const F: &[Item] = fd!();
    pub fn b(x: &(impl ?Sized)) {} pub fn d() { b(&fd!()); let f = fd!(); b(f) }
    pub fn e() -> &'static H { const { &H::default().with_p(true) } }
}
mod consts {
    #[derive(Clone, Copy)] pub struct M<T> { a: T } impl M<f32> { pub const IDENTITY: Self = M { a: 1.0 }; } pub struct S { t: Vec<M<f32>> }
    impl S { pub fn cur(&self) -> &M<f32> { self.t.last().unwrap_or(&M::IDENTITY) } }
    pub trait One { const ONE: Self; } impl One for f32 { const ONE: f32 = 1.0; } impl<T: One> M<T> { pub const I: Self = M { a: T::ONE }; } pub fn g(s: &S) -> &M<f32> { s.t.last().unwrap_or(&M::I) }
    #[derive(Debug)] pub enum Item<'a> { L(&'a [u8]), C(Comp) } #[derive(Debug, Clone, Copy)] pub enum Comp { H(Md), M } #[derive(Debug, Clone, Copy)] pub struct Md { p: bool } impl Md { const fn new() -> Self { Md { p: true } } const fn with(self, p: bool) -> Self { Md { p } } }
    macro_rules! d { () => {{ const D: &[Item<'_>] = &[Item::L(b"x"), Item::C(Comp::H({ let mut v = Md::new(); v.p = false; v }))]; D }} }
    pub enum Tf { R, C(&'static [Item<'static>]) } pub struct Cfg { t: Tf } pub fn c() -> Cfg { Cfg { t: Tf::C(d!()) } } pub fn p(x: &(impl ?Sized + std::fmt::Debug)) -> bool { true } pub fn e() -> u32 { if let true = p(&d!()) { 1 } else { 2 } }
}
fn main() {}
