// The main place of a warning is that of rustc 1.101.
#![allow(dead_code)]
pub struct It<'a>(&'a u8);
pub struct S(u8);
impl S {
    pub fn a(&self) -> It { It(&self.0) }
    pub fn b(&self) -> It<'_> { It(&self.0) }
    pub fn c<'a>(&'a self) -> It { It(&self.0) }
    pub fn d<'a>(&'a self) -> &u8 { &self.0 }
    pub fn e(self: &Self, x: u8) -> Option<It> { let _ = x; Some(It(&self.0)) }
    pub fn f(&mut self) -> (It, It) { (It(&self.0), It(&self.0)) }
}
pub fn g(x: It) -> &u8 { x.0 }
pub fn h(x: It) -> It<'_> { x }
pub fn i(x: &'static u8) -> &u8 { x }
pub fn j(n: u8, x: &It<'_>, y: u8) -> u8 { n + *x.0 + y }
pub fn k(x: &u8) -> Box<dyn Fn(&u8) -> It + '_> { let _ = x; Box::new(|x| It(x)) }
pub fn l(x: &u8) -> impl Iterator<Item = It> { std::iter::once(It(x)) }
pub fn main() { let x = [1u8, 2]; let y: u16 = unsafe { std::mem::transmute(x) }; let _ = (y, main as usize, (main) as i64);
    let z = unsafe { std::mem::transmute::<u32, f32>(1) }; let _ = z; }
