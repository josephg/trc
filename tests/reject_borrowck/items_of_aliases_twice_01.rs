// lifetime
pub trait Pd: Sized { type Lo; type Sy; fn f(l: Self::Lo, x: Vec<B1<Self>>) -> Option<Self::Lo> { None } } pub type Lo<D> = <D as Pd>::Lo; pub type Syn<D> = <D as Pd>::Sy; pub type B1<D> = (Lo<D>, Syn<D>, Lo<D>); pub struct Sy<'i, I>(&'i str, I); pub struct Cx<'i, 'k, I>(&'i I, &'k u8);
impl<'i, 'k, I> Pd for Cx<'i, 'k, I> { type Lo = &'k u8; type Sy = Sy<'i, I>; fn f(l: Self::Lo, x: Vec<B1<Self>>) -> Option<Self::Lo> { let y: &'k str = x.into_iter().next()?.1.0; None } } //~ ERROR
fn main() {}
