// lifetime
pub trait Dt: 'static { type V<'a>: Clone; type W<'a>; } pub struct Ctx<'a, D: Dt>(&'a u8, Vec<D::V<'a>>); #[derive(Clone)] pub struct Va(u8); pub struct Dk; impl Dt for Dk { type V<'a> = Va; type W<'a> = &'a u8; }
type C<'a, D, T = <D as Dt>::W<'a>> = (Ctx<'a, D>, T); fn re<'a>(c: C<'a, Dk>, r: &'a u8) -> &'static u8 { c.1 } //~ ERROR
fn main() {}
