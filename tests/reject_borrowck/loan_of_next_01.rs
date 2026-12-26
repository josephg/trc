// E0499
pub trait NxT<'n, G = &'n Self> { type T; } pub trait Lj: for<'n> NxT<'n> { type Vl; fn op(self) -> Self::Vl; fn ge<'n>(v: &'n mut Self::Vl) -> <Self as NxT<'n>>::T; } pub struct Ws(pub Vec<u8>); impl<'a, 'n> NxT<'n> for &'a mut Ws { type T = &'n mut u8; } impl<'a> Lj for &'a mut Ws { type Vl = &'a mut Vec<u8>; fn op(self) -> Self::Vl { &mut self.0 } fn ge<'n>(v: &'n mut Self::Vl) -> <Self as NxT<'n>>::T { &mut v[0] } } pub struct Jl<J: Lj>(pub J::Vl); impl<J: Lj> Jl<J> { pub fn new(j: J) -> Self { Jl(j.op()) } pub fn next(&mut self) -> Option<<J as NxT<'_>>::T> { Some(J::ge(&mut self.0)) } }
fn e(w: &mut Ws) { let mut l = Jl::new(&mut *w); let b = l.next().unwrap(); let d = l.next(); *b = 1; drop(d); } //~ ERROR
fn main() {}
