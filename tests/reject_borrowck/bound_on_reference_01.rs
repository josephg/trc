// lifetime
struct Fi(u8);
pub fn ck<'a, F: ?Sized>(f: &'a F) -> Vec<&'a Fi> where &'a F: IntoIterator<Item = &'a Fi> { f.into_iter().collect() }
struct Co<F>(F);
impl<'a, F: ?Sized> Co<&'a F> where &'a F: IntoIterator<Item = &'a Fi> { fn go(&self) -> Vec<&'a Fi> { ck(self.0) } fn st(&self) -> Vec<&'static Fi> { vec![] } }
fn h<'a, F: ?Sized>(c: &'a F) -> Option<&'static Fi> where &'a F: IntoIterator<Item = &'a Fi> { for x in c { return Some(x); } None } //~ ERROR
fn main() {}
