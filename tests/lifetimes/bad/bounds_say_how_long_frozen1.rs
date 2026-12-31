#![allow(warnings)]
use std::marker::PhantomData; use std::any::TypeId;
pub trait Sv<'v>: 'v + Sized {} pub trait Send_<'v> {} pub trait Asb<'v>: Sv<'v> + Send_<'v> {} pub trait Fr { type Frozen; }
pub trait Cv<'v>: Sv<'v> + Fr where <Self as Fr>::Frozen: Sv<'static> {}
pub trait Av<'v>: Sized + 'v { type S: Sv<'v>; } pub struct Simple<T>(PhantomData<T>); pub struct Cx<T>(PhantomData<T>);
impl<'v, T: Asb<'v>> Av<'v> for Simple<T> { type S = T; }
pub struct Resv<'v, T: Av<'v>>(PhantomData<&'v T>); pub struct Frz; impl Frz { fn reserve<T: Av<'static>>(&self) -> Resv<'static, T> { loop {} } }
pub struct Typed<'v, T: Sv<'v>>(PhantomData<&'v T>); impl<'v, T: Sv<'v>> Typed<'v, T> { fn new(x: u32) -> Option<Self> { None } }
pub struct Def; impl<'v> Sv<'v> for Def {}
impl<'v, T> Av<'v> for Cx<T> where T: Cv<'v>, T::Frozen: Asb<'static> { type S = T; }
pub fn a<'v, T>(x: T, f: &Frz) where T: Cv<'v>, T::Frozen: Asb<'static> { let r = f.reserve::<Simple<T::Frozen>>(); }
pub fn b<'v, T>(x: T, f: &Frz) where T: Cv<'v>, T::Frozen: Asb<'static> { if TypeId::of::<T::Frozen>() == TypeId::of::<Def>() { let t: Typed<'_, Def> = Typed::new(1).unwrap(); } }
pub fn c<'v, T>(x: T, f: &Frz) where T: Cv<'v>, T::Frozen: Sv<'static> { need::<T::Frozen>(); } fn need<T: 'static>() {}
pub fn wrong<'v, T>(x: T, f: &Frz) where T: Fr, T::Frozen: Sv<'v> { need::<T::Frozen>(); }
fn main() {}
