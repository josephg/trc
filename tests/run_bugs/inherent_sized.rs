// Inherent impls for `T` and for `[T]`, with items of one name.
pub struct Ref<'a, T: ?Sized> { pub inner: &'a T }
impl<'a, T> Ref<'a, T> { pub const fn get(&self) -> &'a T { self.inner } }
impl<'a, T> Ref<'a, [T]> { pub const fn get(&self) -> &&'a [T] { &self.inner } }
impl<'a> Ref<'a, str> { pub fn get(&self) -> usize { self.inner.len() } }
fn main() { println!("{} {:?} {}", Ref { inner: &3 }.get(), Ref { inner: &[1, 2][..] }.get(), Ref { inner: "abc" }.get()); }
