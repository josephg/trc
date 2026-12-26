struct Fi(u8);
pub fn ck<'a, F: ?Sized>(f: &'a F) -> Vec<&'a Fi> where &'a F: IntoIterator<Item = &'a Fi> { f.into_iter().collect() }
struct Co<F>(F);
impl<'a, F: ?Sized> Co<&'a F> where &'a F: IntoIterator<Item = &'a Fi> { fn go(&self) -> Vec<&'a Fi> { ck(self.0) } fn st(&self) -> Vec<&'static Fi> { vec![] } }
fn a<'a, F: ?Sized>(c: &Co<&'a F>) -> Vec<&'a Fi> where &'a F: IntoIterator<Item = &'a Fi> { ck(c.0) }
fn b<F: ?Sized>(c: &F) -> usize where for<'a> &'a F: IntoIterator<Item = &'a Fi> { ck(c).len() }
fn f<'a, F: ?Sized>(c: &'a F) -> Vec<&'static Fi> where &'a F: IntoIterator<Item = &'static Fi> { c.into_iter().collect() }
fn g<'a, F: ?Sized>(c: &'a F) -> u8 where &'a F: IntoIterator<Item = &'a Fi> { let mut n = 0; for x in c { n += x.0; } n }
fn main() {}
