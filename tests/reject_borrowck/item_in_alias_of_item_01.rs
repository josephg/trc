// lifetime

 pub trait Sin { type In; } pub trait Sip { type Inner<'i>; } pub type SiIn<'a, S> = <<S as Sin>::In as Sip>::Inner<'a>; pub struct On<'w, 't, E>(&'w u8, &'t E); impl<E: 'static> Sip for On<'_, '_, E> { type Inner<'i> = On<'i, 'i, E>; } pub struct Ds; pub trait Rn: Sin { fn run<'x>(&mut self, i: <Self::In as Sip>::Inner<'x>) -> &'x u8 where Self::In: Sip; } impl Sin for Ds { type In = On<'static, 'static, u8>; } pub trait Dt { type V<'a>: Clone; type W<'a>; } pub struct Dk; #[derive(Clone)] pub struct Va; impl Dt for Dk { type V<'a> = Va; type W<'a> = &'a u8; } pub type Fp<D> = for<'a> fn(&'a D) -> <D as Dt>::V<'a>; pub type Fw<D> = for<'a> fn(&'a D) -> <D as Dt>::W<'a>; pub type Cw<'a, D, T = <D as Dt>::W<'a>> = (&'a D, T);
fn e<'a>(f: Fw<Dk>, d: &'a Dk) -> &'static u8 { f(d) } //~ ERROR
fn main() {}
