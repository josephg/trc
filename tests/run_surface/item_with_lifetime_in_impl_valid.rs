use std::marker::PhantomData;
trait Rr<'d>: Copy + 'd {}
trait Ob<'d> { type Il<'f>: Iterator<Item = &'d u8> where Self: 'f, 'd: 'f; fn il(&self) -> Result<Self::Il<'_>, u8>; fn im(&self) -> Self::Il<'_>; }
struct No<'d, 'f, R>(PhantomData<(&'d (), &'f (), R)>);
impl<'d, 'f, R> Default for No<'d, 'f, R> { fn default() -> Self { No(PhantomData) } }
impl<'d, 'f, R> Iterator for No<'d, 'f, R> { type Item = &'d u8; fn next(&mut self) -> Option<&'d u8> { None } }
struct Co<'d, R>(R, &'d u8);
struct Pi<'d, 'f, R>(&'f R, &'d u8);
impl<'d, 'f, R> Iterator for Pi<'d, 'f, R> { type Item = &'d u8; fn next(&mut self) -> Option<&'d u8> { Some(self.1) } }
struct Pe<'d, R>(R, &'d u8);
impl<'d, R: Rr<'d>> Ob<'d> for Pq<'d, R> { type Il<'f> = Pi<'d, 'f, R> where Self: 'f, 'd: 'f; fn il(&self) -> Result<Self::Il<'_>, u8> { Ok(Pi(&self.0, self.1)) } fn im(&self) -> Self::Il<'_> { Pi(&self.0, self.1) } }
struct Pq<'d, R>(R, &'d u8);
fn a() { impl<'d, R: Rr<'d>> Ob<'d> for Co<'d, R> { type Il<'f> = No<'d, 'f, R> where Self: 'f, 'd: 'f; fn il(&self) -> Result<Self::Il<'_>, u8> { Ok(Default::default()) } fn im(&self) -> Self::Il<'_> { Default::default() } } }
fn b() { impl<'d, R: Rr<'d>> Ob<'d> for Pe<'d, R> { type Il<'f> = Pi<'d, 'f, R> where Self: 'f, 'd: 'f; fn il(&self) -> Result<Self::Il<'_>, u8> { Ok(Pi(&self.0, self.1)) } fn im(&self) -> Self::Il<'_> { Pi(&self.0, self.1) } } }
fn e<'d, R: Rr<'d>>(p: &Pq<'d, R>) -> Option<&'d u8> { p.im().next() }
fn g<'d, R: Rr<'d>>(p: &Pq<'d, R>) -> Option<&'d u8> { p.il().ok()?.next() }
fn main() {}
