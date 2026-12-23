// `where Self: Sized` on methods of types that never have a size: they can be there, not called.
trait K { fn only() -> u8 where Self: Sized; fn size(&self) -> usize { 1 } }
impl<T> K for [T] { fn only() -> u8 where Self: Sized { 3 } }
impl<T> K for (T, u8) { fn only() -> u8 where Self: Sized { 4 } }
struct W<T: ?Sized>(T); impl<T: Copy> W<[T]> { fn never(&self) where [T]: Sized {} fn len(&self) -> usize { self.0.len() } }
fn main() { println!("{} {}", <(u16, u8) as K>::only(), [1u8][..].size()); let w: &W<[u8]> = &W([1, 2]); println!("{}", w.len()); }
