trait Li<I>: Iterator<Item = I> {}
impl<I, T> Li<I> for T where T: Iterator<Item = I> {}
trait En { fn it<D>(d: &[D]) -> impl Li<&D>; fn iw<D>(d: &[D]) -> impl Iterator<Item = &D>; fn ix<'a, D>(d: &'a [D]) -> impl Li<&'a D>; }
struct Le;
impl En for Le { fn it<D>(d: &[D]) -> impl Li<&D> { d.iter() } fn iw<D>(d: &[D]) -> impl Iterator<Item = &D> { d.iter() } fn ix<'a, D>(d: &'a [D]) -> impl Li<&'a D> { d.iter() } }
impl Le { fn ow<D>(d: &[D]) -> impl Li<&D> { d.iter() } }
struct Fr; impl Fr { fn fr<D>(d: &[D]) -> impl Li<&D> { d.iter() } fn fp<'a, D>(d: &'a [D]) -> impl Li<&'a D> { d.iter() } }
fn i(d: &[u8]) -> Option<&u8> { let mut i = Fr::fr(d); i.next() }
fn j(d: &[u8]) -> Option<&u8> { let mut i = Le::it(d); i.next() }
fn main() {}
