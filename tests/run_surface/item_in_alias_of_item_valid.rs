
 pub trait Sin { type In; } pub trait Sip { type Inner<'i>; } pub type SiIn<'a, S> = <<S as Sin>::In as Sip>::Inner<'a>; pub struct On<'w, 't, E>(&'w u8, &'t E); impl<E: 'static> Sip for On<'_, '_, E> { type Inner<'i> = On<'i, 'i, E>; } pub struct Ds; pub trait Rn: Sin { fn run<'x>(&mut self, i: <Self::In as Sip>::Inner<'x>) -> &'x u8 where Self::In: Sip; } impl Sin for Ds { type In = On<'static, 'static, u8>; } pub trait Dt { type V<'a>: Clone; type W<'a>; } pub struct Dk; #[derive(Clone)] pub struct Va; impl Dt for Dk { type V<'a> = Va; type W<'a> = &'a u8; } pub type Fp<D> = for<'a> fn(&'a D) -> <D as Dt>::V<'a>; pub type Fw<D> = for<'a> fn(&'a D) -> <D as Dt>::W<'a>; pub type Cw<'a, D, T = <D as Dt>::W<'a>> = (&'a D, T);
fn a() {}
fn b() {} impl Rn for Ds { fn run<'x>(&mut self, i: SiIn<'x, Self>) -> &'x u8 { i.0 } }
fn c<'a>(f: Fp<Dk>, d: &'a Dk, r: &'a u8) -> &'a u8 { let _x = f(d); r }
fn d<'a>(f: Fw<Dk>, d: &'a Dk) -> &'a u8 { f(d) }
fn f<'a>(c: Cw<'a, Dk>) -> &'a u8 { c.1 }
fn h<'x>(i: SiIn<'x, Ds>) -> &'x u8 { i.0 }
fn main() {}
