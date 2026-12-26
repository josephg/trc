// lifetime
pub trait Dt: 'static { type V<'a>; }
pub trait Du { type V<'a>; }
pub trait Dv { type V<'a> where Self: 'a; fn v<'a>(&'a self) -> Self::V<'a>; }
pub trait Dw { type V<'a, 'b: 'a>; type W<'a, 'b> where 'b: 'a; }
fn e<'a, 'b, D: Du>(v: Vec<D::V<'a>>, x: &'a u8) -> &'b u8 { drop(v); x } //~ ERROR
fn main() {}
