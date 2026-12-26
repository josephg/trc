// lifetime
pub trait Dt: 'static { type V<'a>: Clone; type W<'a>; } pub struct Ctx<'a, D: Dt>(&'a u8, Vec<D::V<'a>>); #[derive(Clone)] pub struct Va(u8); pub struct Dk; impl Dt for Dk { type V<'a> = Va; type W<'a> = &'a u8; }
type R<D> = for<'a> fn(&'a D) -> <D as Dt>::W<'a>; fn re<'a>(f: R<Dk>, c: &'a Dk, r: &'a u8) -> &'static u8 { let x = f(c); x } //~ ERROR
fn main() {}
