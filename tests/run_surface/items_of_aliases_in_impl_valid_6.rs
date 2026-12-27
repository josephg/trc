pub trait Pd: Sized { type Lo; type Sy; fn f(x: B1<Self>) {} fn g(x: B2<Self>) {} fn h(x: Vec<B1<Self>>) {} fn i(x: Option<B3<Self>>) {} fn j(x: B3<Self>) {} } pub type Lo<D> = <D as Pd>::Lo; pub type Syn<D> = <D as Pd>::Sy; pub type B1<D> = (Lo<D>, Syn<D>); pub type B2<D> = (Syn<D>, u8, Syn<D>); pub type B3<D> = Result<Lo<D>, Syn<D>>; pub struct Sy<'i, I>(&'i str, I); pub struct Cx<'i, I>(&'i I);
impl<'i, I> Pd for Cx<'i, I> { type Lo = &'i u8; type Sy = Sy<'i, I>; } impl<'i, I> Cx<'i, I> { fn a(&self) {} }
fn main() {}
