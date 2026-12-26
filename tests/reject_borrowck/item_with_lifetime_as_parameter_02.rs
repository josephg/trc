// lifetime
pub trait Dt: 'static { type V<'a>; }
pub trait Du { type V<'a>; }
pub trait Dv { type V<'a> where Self: 'a; fn v<'a>(&'a self) -> Self::V<'a>; }
pub trait Dw { type V<'a, 'b: 'a>; type W<'a, 'b> where 'b: 'a; }
fn f<'a, 'b, D: Du>(v: D::V<'a>, x: &'a u8, y: &'b u8) -> &'b u8 { drop(v); let _ = y; x } //~ ERROR
fn main() {}
