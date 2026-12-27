// lifetime
pub trait Pd: Sized { type Lo; type Sy; fn f(l: Self::Lo, x: B1<Self>, y: B2<Self>) -> Option<Self::Lo> { None } } pub type B1<D, U = u8> = (<D as Pd>::Lo, <D as Pd>::Sy, U); pub type B2<D, U = <D as Pd>::Sy> = (<D as Pd>::Lo, Vec<U>); pub struct Sy<'i, I>(&'i str, I); pub struct Cx<'i, 'k, I>(&'i I, &'k u8);
impl<'i, 'k, I> Pd for Cx<'i, 'k, I> { type Lo = &'k u8; type Sy = Sy<'i, I>; fn f(l: Self::Lo, x: B1<Self>, y: B2<Self>) -> Option<Self::Lo> { let z: &'k str = y.1.into_iter().next()?.0; Some(y.0) } } //~ ERROR
fn main() {}
