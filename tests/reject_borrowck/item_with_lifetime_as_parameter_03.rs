// lifetime
pub trait Dt: 'static { type V<'a>; }
pub trait Du { type V<'a>; }
pub trait Dv { type V<'a> where Self: 'a; fn v<'a>(&'a self) -> Self::V<'a>; }
pub trait Dw { type V<'a, 'b: 'a>; type W<'a, 'b> where 'b: 'a; }
fn n<'a, 'b, D: Dv>(v: D::V<'a>, d: &'b D) -> D::V<'a> { drop(v); d.v() } //~ ERROR
fn main() {}
