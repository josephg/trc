pub trait Dt: 'static { type V<'a>; }
pub trait Du { type V<'a>; }
pub trait Dv { type V<'a> where Self: 'a; fn v<'a>(&'a self) -> Self::V<'a>; }
pub trait Dw { type V<'a, 'b: 'a>; type W<'a, 'b> where 'b: 'a; }
fn g<'a, D: Du>(v: D::V<'a>, w: D::V<'a>) -> [D::V<'a>; 2] { [v, w] }
fn h<'a, D: Dv>(v: D::V<'a>, d: &'a D) -> [D::V<'a>; 2] { [v, d.v()] }
fn i<'a, 'b, D: Dw>(v: D::V<'a, 'b>, y: &'b u8) -> &'a u8 { drop(v); y }
fn j<'a, 'b, D: Dw>(v: D::W<'a, 'b>, y: &'b u8) -> &'a u8 { drop(v); y }
fn k<'a, 'b, D: Dv>(v: <&'b D as Dv>::V<'a>, y: &'b u8) -> &'a u8 where &'b D: Dv { drop(v); y }
fn l<'a, D: Dv>(v: D::V<'a>) -> Box<dyn FnOnce() + 'a> { Box::new(move || drop(v)) }
fn m<'a, D: Dv + 'a>(v: D::V<'a>) -> Box<dyn Fn() + 'a> where D::V<'a>: 'a { let v = Some(v); Box::new(move || { let _ = &v; }) }
fn o<'a, D: Dv>(v: D::V<'a>, d: D) -> Box<dyn std::any::Any + 'a> where D: 'static { drop(v); Box::new(d) }
fn p<'a, D: Dv>(v: D::V<'a>, d: D) -> impl Sized + 'a { drop(v); d }
fn main() {}
