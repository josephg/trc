#![allow(dead_code)]
use std::pin::Pin;
mod m { use std::pin::Pin;
pub struct P<F> { f: F, n: u8 }
const _: () = { pub(super) struct Pr<'a, F> { f: Pin<&'a mut F>, n: &'a mut u8 } impl<F> P<F> { pub(super) fn project<'a>(self: Pin<&'a mut Self>) -> Pr<'a, F> { unsafe { let Self { f, n } = self.get_unchecked_mut(); Pr { f: Pin::new_unchecked(f), n } } } } };
impl<F> P<F> { pub fn new(f: F) -> Self { P { f, n: 3 } } pub fn go(self: Pin<&mut Self>) -> u8 { let mut p = self.project(); let _: &mut F = unsafe { p.f.as_mut().get_unchecked_mut() }; *p.n } } }
fn main() { let mut p = m::P::new(5); println!("{}", Pin::new(&mut p).go()); }
