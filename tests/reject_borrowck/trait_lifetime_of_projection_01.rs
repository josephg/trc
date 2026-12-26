// lifetime
pub trait Rf<'a> { type Ref: 'a; } pub struct Co; pub struct Mu; pub struct Ad<M, T: ?Sized>(std::marker::PhantomData<M>, std::marker::PhantomData<T>);
impl<'a, T: ?Sized + 'a> Rf<'a> for Ad<Co, T> { type Ref = &'a T; } impl<'a, T: ?Sized + 'a> Rf<'a> for Ad<Mu, T> { type Ref = &'a mut T; } pub type Re<'a, M, T> = <Ad<M, T> as Rf<'a>>::Ref;
pub enum Dom<'a, M, T> where Ad<M, [T]>: Rf<'a>, Ad<M, T>: Rf<'a> { A { body: Re<'a, M, [T]>, h: Re<'a, M, T> }, B(&'a u8) }
pub enum Do2<'a, M, T> where Ad<M, [T]>: Rf<'a> { A { body: <Ad<M, [T]> as Rf<'a>>::Ref }, B(&'a u8) }
fn f<'a, 'b, T>(b: &'a [T], h: &'b T) -> Dom<'a, Co, T> { Dom::A { body: b, h } } //~ ERROR
fn main() {}
