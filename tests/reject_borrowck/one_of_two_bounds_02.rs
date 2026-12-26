// E0597
use std::ffi::OsString; use std::borrow::Cow;
pub struct A1; impl A1 { fn i(&self, c: &u8, x: impl IntoIterator<Item = impl Into<OsString>>,) { let _ = c; for a in x { let _: OsString = a.into(); } } }
pub struct A2; impl A2 { fn i(&self, x: impl IntoIterator<Item = impl Into<OsString>>) { for a in x { let _: OsString = a.into(); } } }
pub trait Cmp<T> { fn c(&self, t: T) -> bool; } pub struct Cl<T>(T); pub fn t1<I: Cmp<Cl<&'static str>> + Cmp<char>>(i: &mut I) -> bool { i.c('a') && i.c(Cl("b")) }
pub trait Str { type C; fn cp(&self) -> Self::C; fn re(&mut self, c: &Self::C); } pub struct Ck<T, S>(T, std::marker::PhantomData<S>); pub struct Tk<'t>{ i: &'t [u8] }
impl<'t> Str for Tk<'t> { type C = Ck<&'t [u8], Self>; fn cp(&self) -> Self::C { Ck(self.i, std::marker::PhantomData) } fn re(&mut self, c: &Self::C) { self.i = c.0; } }
impl<'i> Str for &'i [u8] { type C = Ck<&'i [u8], Self>; fn cp(&self) -> Self::C { Ck(self, std::marker::PhantomData) } fn re(&mut self, c: &Self::C) { *self = c.0; } }
pub struct Sg<'a, S: 'a + ToOwned + ?Sized> where S::Owned: std::fmt::Debug { s: Cow<'a, S> } pub trait Aw { type W: ?Sized; fn ws(&mut self, s: &Self::W); }
fn d<'t>(t: &mut Tk<'t>) { let v = vec![1]; let o = Tk { i: &v }; let k = o.cp(); t.re(&k); } //~ E0597
fn main() {}
