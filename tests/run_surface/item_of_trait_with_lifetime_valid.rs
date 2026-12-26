pub trait Lo<'s>: Sized { type Er: Default + 's; type Ex; fn lex(l: &mut Lr<'s, Self>) -> Option<Result<Self, Self::Er>>; } pub struct Lr<'s, T: Lo<'s>> { pub s: &'s str, pub e: T::Ex } impl<'s, T: Lo<'s>> Lr<'s, T> { pub fn sl(&self) -> &'s str { self.s } } pub enum Cr<'s, L: Lo<'s>> { Emit(L), Er(L::Er), De, Sk } pub enum Cw<'s, L> where L: Lo<'s> { Er(L::Er) } pub struct Cs<'s, L: Lo<'s>> { er: L::Er, p: std::marker::PhantomData<&'s L> } pub enum Cp<L: for<'x> Lo<'x>> { A(<L as Lo<'static>>::Er) } #[derive(Default)] pub enum Le<'s> { U(&'s str), #[default] O } pub struct Tk<'a>(&'a [u8]); impl<'a, 's> Lo<'s> for Tk<'a> { type Er = Le<'s>; type Ex = &'a Vec<u8>; fn lex(l: &mut Lr<'s, Self>) -> Option<Result<Self, Self::Er>> { None } } pub fn me<'s, 'a>(l: &mut Lr<'s, Tk<'a>>) -> <Tk<'a> as Lo<'s>>::Er { let e = Le::U(l.sl()); e.into() }
fn a<'s, 'a>(l: &mut Lr<'s, Tk<'a>>) -> Cr<'s, Tk<'a>> { Cr::Er(me(l)) }
fn e<'s, 'a>(x: Cw<'s, Tk<'a>>, y: Cs<'s, Tk<'a>>) -> [Le<'s>; 2] { let Cw::Er(e) = x; [e, y.er] }
fn g<'s, L: Lo<'s>>(l: &mut Lr<'s, L>, e: L::Er) -> Cr<'s, L> { Cr::Er(e) }
fn h<'s, 'a>(s: &'s str) -> Cs<'s, Tk<'a>> { Cs { er: Le::U(s), p: Default::default() } }
fn i<'s, 'a>(s: &'a str) -> Cs<'s, Tk<'a>> { Cs { er: Le::U(s), p: Default::default() } }
fn main() {}
