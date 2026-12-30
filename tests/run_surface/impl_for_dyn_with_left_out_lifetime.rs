// A lifetime left out within the `dyn` of an impl header.
trait R { fn n(&self) -> usize; fn at(&self, i: usize) -> u8; }
impl R for dyn AsRef<&[u8]> { fn n(&self) -> usize { self.as_ref().len() } fn at(&self, i: usize) -> u8 { self.as_ref()[i] } }
struct W<'a>(&'a [u8]); impl<'a> AsRef<&'a [u8]> for W<'a> { fn as_ref(&self) -> &&'a [u8] { &self.0 } }
fn main() { let w = W(&[1, 2, 3]); let d: &dyn AsRef<&[u8]> = &w; println!("{} {}", d.n(), d.at(2));
  let r: std::ops::RangeInclusive<&dyn std::fmt::Debug> = &1..=&"a"; println!("{:?}", r); let q: std::ops::RangeTo<i64> = ..3; println!("{q:?}"); }
