//@ a.rs
// `table.as_ref()` has one type here, but two in a program with `b`, which this crate does not know. The bodies of
// generic fns are read again there.
pub fn first<T: Copy>(table: &[T; 4]) -> T { *table.as_ref().first().unwrap() }
pub fn count<T>(table: &[T; 4]) -> usize { table.as_ref().len() }
pub fn sum(bytes: impl AsRef<[u8]>, from: usize) -> u64 {
    let part = &bytes.as_ref()[from..];
    let (_, whole, rest) = unsafe { part.as_ref().align_to::<u64>() };
    whole.iter().sum::<u64>() + rest.len() as u64
}
pub struct Bytes(pub Vec<u8>);
impl Bytes {
    pub fn fold<H: FnMut(u8)>(&self, mut f: H) { for b in self.0.as_slice().as_ref().iter() { f(*b); } }
}
//@ b.rs
pub struct Name(pub str);
impl AsRef<Name> for [u8] {
    fn as_ref(&self) -> &Name { unsafe { &*(std::str::from_utf8(self).unwrap() as *const str as *const Name) } }
}
pub struct Many<T>(pub [T; 4]);
impl<T> AsRef<Many<T>> for [T; 4] { fn as_ref(&self) -> &Many<T> { unsafe { &*(self as *const [T; 4] as *const Many<T>) } } }
pub struct Four;
impl AsRef<Four> for [i64; 4] { fn as_ref(&self) -> &Four { &Four } }
impl AsRef<Four> for [u8; 4] { fn as_ref(&self) -> &Four { &Four } }
//@ c.rs: a b
// Neither does what a crate between them sees matter.
pub fn both<T: Copy>(x: &[T; 4]) -> T { a::first(x) }
//@ main.rs: a b c io
fn main() {
    io::n(a::first(&[3i64, 4, 5, 6]));
    io::n(c::both(&[9u8, 4, 5, 6]) as i64);
    io::n(a::count(&[1u8; 4]) as i64);
    io::n((a::sum(vec![0u8; 0], 0) == 0) as i64);
    let mut sum = 0;
    a::Bytes(vec![1, 2, 3]).fold(|b| sum += b as i64);
    io::n(sum);
    let name: &b::Name = b"abc"[..].as_ref();
    io::s(&name.0);
    io::s("\n");
}
//@ expected
3
9
4
1
6
abc
