mod part1 {
pub trait Dt: 'static { type V<'a>: Clone; type W<'a>; } pub struct Ctx<'a, D: Dt>(&'a u8, Vec<D::V<'a>>); #[derive(Clone)] pub struct Va(u8); pub struct Dk; impl Dt for Dk { type V<'a> = Va; type W<'a> = &'a u8; }
type R<D> = for<'a> fn(Ctx<'a, D>) -> <D as Dt>::V<'a>; fn re<'a>(f: R<Dk>, c: Ctx<'a, Dk>, r: &'a u8) -> &'a u8 { let _x = f(c); r }
}
mod part2 {
pub trait Dt: 'static { type V<'a>: Clone; type W<'a>; } pub struct Ctx<'a, D: Dt>(&'a u8, Vec<D::V<'a>>); #[derive(Clone)] pub struct Va(u8); pub struct Dk; impl Dt for Dk { type V<'a> = Va; type W<'a> = &'a u8; }
type R<D> = for<'a> fn(&'a D) -> <D as Dt>::V<'a>; fn re<'a>(f: R<Dk>, c: &'a Dk, r: &'a u8) -> &'a u8 { let _x = f(c); r }
}
mod part3 {
pub trait Dt: 'static { type V<'a>: Clone; type W<'a>; } pub struct Ctx<'a, D: Dt>(&'a u8, Vec<D::V<'a>>); #[derive(Clone)] pub struct Va(u8); pub struct Dk; impl Dt for Dk { type V<'a> = Va; type W<'a> = &'a u8; }
type R<D> = for<'a> fn(&'a D) -> <D as Dt>::W<'a>; fn re<'a>(f: R<Dk>, c: &'a Dk, r: &'a u8) -> &'a u8 { let x = f(c); x }
}
mod part4 {
pub trait Dt: 'static { type V<'a>: Clone; type W<'a>; } pub struct Ctx<'a, D: Dt>(&'a u8, Vec<D::V<'a>>); #[derive(Clone)] pub struct Va(u8); pub struct Dk; impl Dt for Dk { type V<'a> = Va; type W<'a> = &'a u8; }
type C<'a, D, T = <D as Dt>::V<'a>> = (Ctx<'a, D>, T); fn re<'a>(c: C<'a, Dk>, r: &'a u8) -> &'a u8 { c.0.0 }
}
mod part5 {
pub trait Dt: 'static { type V<'a>: Clone; type W<'a>; } pub struct Ctx<'a, D: Dt>(&'a u8, Vec<D::V<'a>>); #[derive(Clone)] pub struct Va(u8); pub struct Dk; impl Dt for Dk { type V<'a> = Va; type W<'a> = &'a u8; }
type C<'a, D, T = <D as Dt>::W<'a>> = (Ctx<'a, D>, T); fn re<'a>(c: C<'a, Dk>, r: &'a u8) -> &'a u8 { c.1 }
}
mod part6 {
pub trait Dt: 'static { type V<'a>: Clone; type W<'a>; } pub struct Ctx<'a, D: Dt>(&'a u8, Vec<D::V<'a>>); #[derive(Clone)] pub struct Va(u8); pub struct Dk; impl Dt for Dk { type V<'a> = Va; type W<'a> = &'a u8; }
type C<'a, D, T = <D as Dt>::V<'a>> = (Ctx<'a, D>, T); type R<D> = for<'a> fn(C<'a, D>) -> &'a u8; fn re<'a>(f: R<Dk>, c: C<'a, Dk>, r: &'a u8) -> &'a u8 { f(c) }
}
mod part7 {
pub trait Dt: 'static { type V<'a>: Clone; type W<'a>; } pub struct Ctx<'a, D: Dt>(&'a u8, Vec<D::V<'a>>); #[derive(Clone)] pub struct Va(u8); pub struct Dk; impl Dt for Dk { type V<'a> = Va; type W<'a> = &'a u8; }
pub struct Ex<'a, V>(&'a V); type X<'a, T, V = T> = Result<T, Ex<'a, V>>; type R<D> = for<'a> fn(&'a D) -> X<'a, <D as Dt>::V<'a>>; fn re<'a>(f: R<Dk>, c: &'a Dk, r: &'a u8) -> &'a u8 { let _x = f(c); r }
}
mod part8 {
pub trait Dt: 'static { type V<'a>: Clone; type W<'a>; } pub struct Ctx<'a, D: Dt>(&'a u8, Vec<D::V<'a>>); #[derive(Clone)] pub struct Va(u8); pub struct Dk; impl Dt for Dk { type V<'a> = Va; type W<'a> = &'a u8; }
type R<D> = for<'a> fn(&'a D) -> Box<dyn Iterator<Item = <D as Dt>::V<'a>> + 'a>; fn re<'a>(f: R<Dk>, c: &'a Dk, r: &'a u8) -> &'a u8 { let _x = f(c); r }
}
mod part9 {
pub trait Dt: 'static { type V<'a>: Clone; type W<'a>; } pub struct Ctx<'a, D: Dt>(&'a u8, Vec<D::V<'a>>); #[derive(Clone)] pub struct Va(u8); pub struct Dk; impl Dt for Dk { type V<'a> = Va; type W<'a> = &'a u8; }
type B<'a, T> = Box<dyn Iterator<Item = T> + 'a>; type R<D> = for<'a> fn(&'a D) -> B<'a, <D as Dt>::V<'a>>; fn re<'a>(f: R<Dk>, c: &'a Dk, r: &'a u8) -> &'a u8 { let _x = f(c); r }
}
fn main() {}
