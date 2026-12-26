struct Lx<I> { i: I }
struct Tk<'a>(&'a [u8]);
struct It<'a>(&'a [u8]);
pub fn lex(v: u8, i: &[u8]) -> Lx<impl Iterator<Item = Result<Tk<'_>, u8>>> { Lx { i: std::iter::once(Ok(Tk(i))) } }
pub fn inn<'i, I: Iterator<Item = Result<Tk<'i>, u8>>>(n: bool, t: &mut Lx<I>) -> impl Iterator<Item = Result<It<'i>, u8>> + use<'_, 'i, I> { std::iter::from_fn(move || Some(Ok(It(t.i.next()?.ok()?.0)))) }
pub fn par<'i: 'r, 'r, I: Iterator<Item = Result<Tk<'i>, u8>>>(v: u8, t: &'r mut Lx<I>) -> impl Iterator<Item = Result<It<'i>, u8>> + use<'i, 'r, I> { inn(false, t) }
fn a(s: &[u8]) -> usize { let mut l = lex(1, s); let a = par(1, &mut l); a.count() }
fn b(s: &[u8]) -> Vec<&[u8]> { let mut l = lex(1, s); let a = par(1, &mut l); a.map(|x| x.ok().unwrap().0).collect() }
fn main() {}
