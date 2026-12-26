
 use std::marker::PhantomData as Ph; pub trait Ar { type Ad; } impl<T: ?Sized> Ar for Ph<T> { type Ad = Ph<T>; } pub trait De<T> { fn de(&self) -> T; } impl<T: ?Sized> De<Ph<T>> for Ph<T> { fn de(&self) -> Ph<T> { Ph } } pub struct Ex<'a, A>(Ph<&'a A>); pub struct Af<'a, A>(<Ph<&'a A> as Ar>::Ad) where Ph<&'a A>: Ar;
fn a() {}
fn b<'a, A>(t: &Af<'a, A>) -> Ex<'a, A> where Ph<&'a A>: Ar, <Ph<&'a A> as Ar>::Ad: De<Ph<&'a A>> { Ex(<<Ph<&'a A> as Ar>::Ad as De<Ph<&'a A>>>::de(&t.0)) }
fn d<'a, A>(t: Af<'a, A>) -> Ph<&'a A> where Ph<&'a A>: Ar<Ad = Ph<&'a A>> { t.0 }
fn main() {}
