pub trait Tr { type A; }
pub struct M<O, V: Tr, F = fn(&<V as Tr>::A) -> &O>(pub F, pub V, pub O);
impl Tr for () { type A = (); }
impl<'a> Tr for &'a u8 { type A = &'a u8; }
pub trait Fo: Sized { type Ga<T: Fo>; type Ba; fn fo(self) -> (<Self as Fo>::Ga<u32>, <Self as Fo>::Ga<Self>); }
impl Fo for u32 { type Ga<T: Fo> = (); type Ba = u8; fn fo(self) -> (<Self as Fo>::Ga<u32>, <Self as Fo>::Ga<Self>) { ((), ()) } }
fn a(m: M<u8, ()>) -> M<u8, ()> { m }
fn b<'a>(m: M<u8, &'a u8>) -> M<u8, &'a u8> { m }
fn d(m: M<M<u8, ()>, ()>) -> M<M<u8, ()>, ()> { m }
fn g<'a>(m: &M<u8, &'a u8>, x: &'a u8) -> u8 { let y = &x; *(m.0)(y) }
fn main() {}
