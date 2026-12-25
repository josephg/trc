use std::any::Any;
pub trait Shape: Any { fn a(&self) -> u8; } pub trait Disp { fn contact(&self, p: &u8, a: &dyn Shape, b: &dyn Shape) -> Result<Option<u32>, ()>; }
pub trait Comp { fn at(&self, i: u32, f: &mut dyn FnMut(Option<&u8>, &dyn Shape, Option<&dyn Shape>)); } pub struct R<'a, S: ?Sized>(pub &'a S);
fn a<S: ?Sized + Comp, D: ?Sized + Disp>(s: &S, d: &D, p: &u8, sh: &dyn Shape) -> Option<u32> { let mut r = None::<u32>; s.at(0, &mut |q, part, _| { if let Ok(Some(c)) = d.contact(q.unwrap_or(p), part, sh) { r = Some(c); } }); r }
fn b(s: &dyn Fn(&dyn Shape), sh: &dyn Shape) { s(sh); }
fn c(d: &dyn Fn(&dyn Fn(&dyn Shape)), k: &dyn Fn(&dyn Shape, &dyn Shape), sh: &dyn Shape) { d(&|x| k(x, sh)); }
fn d(sh: &dyn Shape) -> Box<dyn Fn(&dyn Shape) -> u8> { Box::new(|x| x.a()) }
fn e(f: &dyn Fn(&dyn Shape, &dyn Shape) -> Box<dyn Shape>, sh: &'static dyn Shape) -> u8 { f(sh, sh).a() }
fn f<'a>(k: &dyn Fn(&dyn Shape), sh: &'a (dyn Shape + 'a)) { k(sh); } //~ borrowed data escapes outside of function
fn g(k: &dyn Fn(&dyn Disp), d: &dyn Disp) { k(d); }
fn main() {}
