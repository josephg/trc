// E0080: the library, which writes no instructions for its fns, is accepted, and who uses one with a type that it isn't for is told
//@ env
DERUST_STRICT=
//@ a.rs
struct Fits<T>(T);
impl<T> Fits<T> { const ROOM: usize = 4 - std::mem::size_of::<T>(); } //~+
fn inner<T>(_t: &T) -> usize { Fits::<T>::ROOM }
pub fn outer<T>(t: T) -> usize { inner(&t) }
pub fn fine() -> u32 { outer(1u8); 7 }
//@ main.rs: a
fn main() { a::fine(); a::outer(1u64); } //~
