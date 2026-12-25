use std::cell::Cell;
struct Co<'a, T>(&'a [T]);
impl<'a, T> Co<'a, T> { fn get(&self) -> &'a T { &self.0[0] } }
fn shorter<'a, 'b: 'a>(x: &'b u8, _: &'a u8) -> &'a u8 { x }
fn implied<'a, 'b>(x: &'a &'b u8) -> &'a u8 { *x }
fn cell<'a>(c: &Cell<&'a u8>, x: &'a u8) { c.set(x); }
fn hr(f: for<'a> fn(&'a u8) -> &'a u8, x: &u8) -> &u8 { let g: fn(&_) -> &_ = f; g(x) }
fn boxed<'a, T: std::fmt::Debug + 'a>(t: T) -> Box<dyn std::fmt::Debug + 'a> { Box::new(t) }
fn id(x: &u8) -> &u8 { x }
fn main() { let (a, b) = (1, 2); let c = Cell::new(&a); cell(&c, &b); let r = &b;
 println!("{} {} {} {} {:?} {}", c.get(), shorter(&a, &b), implied(&r), hr(id, &a), boxed(&a), Co(&[5]).get()); }
