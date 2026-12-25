use std::fmt::Debug;
pub trait Cs { fn map(&self, f: &mut dyn FnMut(Option<&u8>, &dyn Debug, Option<&dyn Debug>)); }
pub trait Qd { fn contact(&self, p: &u8, a: &dyn Debug, b: &dyn Debug, n: u8) -> Result<Option<u8>, ()>; }
pub trait Oi { fn it(&self) -> Option<Box<dyn Iterator<Item = u8> + '_>>; }
pub fn obj<T: 'static, F>(_: T, _: F) where F: for<'a> Fn(&'a T) -> Box<dyn Iterator<Item = u8> + Send + 'a> {}
pub fn obj2<T: 'static, F>(_: T, _: F) where F: for<'a> Fn(&'a T) -> Box<dyn Iterator<Item = u8> + 'a> {}
pub struct Lw<I>(pub usize, pub I); impl<I: Iterator> Iterator for Lw<I> { type Item = I::Item; fn next(&mut self) -> Option<I::Item> { self.1.next() } }
pub fn obj3<T: Send + Sync + 'static, F>(_: T, _: F) where F: for<'a> Fn(&'a T) -> Box<dyn Iterator<Item = u8> + Send + Sync + 'a> + Send + Sync + 'static {}
pub trait Oj: Send + Sync { fn it(self: &std::sync::Arc<Self>) -> Option<Box<dyn Iterator<Item = u8> + Send + Sync>> where Self: 'static; }
pub struct Lv<I: Send + Sync>(pub usize, pub I); impl<I: Iterator<Item = u8> + Send + Sync> Iterator for Lv<I> { type Item = u8; fn next(&mut self) -> Option<I::Item> { self.1.next() } }
pub trait Po { fn inv(&self, x: &u8) -> u8; } impl Po for Option<&u8> { fn inv(&self, x: &u8) -> u8 { *x } }
pub struct Rf<'a, S: ?Sized>(pub &'a S);
fn a<D: ?Sized + Qd>(c: &dyn Cs, d: &D, s: &dyn Debug) { c.map(&mut |x, p, _| { if let Ok(Some(_c)) = d.contact(x.unwrap(), p, s, 1) { } }); }
fn b<D: ?Sized + Qd>(c: &dyn Cs, d: &D, s: &dyn Debug) { c.map(&mut |x, p, _| { if let Ok(Some(_c)) = d.contact(x.unwrap(), s, p, 1) { } }); }
fn c<D: Qd>(c: &dyn Cs, d: &D, s: &dyn Debug) { let mut r = None; c.map(&mut |x, p, _| { if let Ok(Some(y)) = d.contact(x.unwrap(), p, s, 1) { let q = r.is_none_or(|z| y < z); if q { r = Some(y); } } }); }
fn e<T: Oi + 'static>(t: T, n: usize) { obj2(t, move |s| Box::new(Lw(n, (0..n).flat_map(move |_| { s.it().unwrap_or_else(|| Box::new(std::iter::repeat(1).take(n))) })))); }
fn f<T: Oi + 'static>(t: T, n: usize) { obj2(t, move |s| Box::new((0..n).flat_map(move |_| s.it().unwrap()))); }
fn g<T: Oi + 'static>(t: T, n: usize) { obj2(t, move |s| Box::new((0..n).map(move |_| s.it().unwrap().count() as u8))); }
fn h<T: Oi + 'static>(t: T) { obj2(t, move |s| Box::new(s.it().unwrap())); }
fn j<T: Send + Sync + 'static>(t: T, n: usize) { obj3(t, move |s| Box::new((0..n).map(move |_| { let _ = s; 1 }))); }
fn k<T: Oj + 'static>(t: std::sync::Arc<T>, n: usize) { obj3(t, move |s| Box::new(Lv(n, (0..n).flat_map(move |_| { s.it().unwrap_or_else(|| Box::new(std::iter::repeat(1).take(n))) })))); }
fn l<T: Oj + 'static>(t: std::sync::Arc<T>, n: usize) { obj3(t, move |s| Box::new((0..n).flat_map(move |_| s.it().unwrap()))); }
fn m<D: ?Sized + Qd>(c: Rf<'_, dyn Cs>, d: &D, q: &u8, s: &dyn Debug) { c.0.map(&mut |x, p, _| { if let Ok(Some(_c)) = d.contact(&x.inv(q), p, s, 1) { } }); }
fn n<D: ?Sized + Qd, C: ?Sized + Cs>(c: Rf<'_, C>, d: &D, q: &u8, s: &dyn Debug) -> Option<(usize, u8)> { let mut r = None::<(usize, u8)>; for i in 0..3 { c.0.map(&mut |x, p, _| { if let Ok(Some(mut c)) = d.contact(&x.inv(q), p, s, 1) { let w = r.is_none_or(|(_, b)| c < b); if w { c += 1; r = Some((i, c)); } } }); } r }
fn o<D: ?Sized + Qd>(c: &dyn Cs, d: &D, q: &u8, s: &dyn Debug) { c.map(&mut |_, p, _| { let _ = d.contact(q, p, s, 1); }); }
fn p<D: Qd>(c: &dyn Cs, d: &D, q: &u8, s: &dyn Debug) { c.map(&mut |_, p, _| { let _ = d.contact(q, p, s, 1).is_ok(); }); }
fn main() {}
