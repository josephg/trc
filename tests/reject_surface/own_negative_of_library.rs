// The library says `impl<T: ?Sized> !DerefMut for &T`.
struct Mine;
impl std::ops::DerefMut for &Mine { fn deref_mut(&mut self) -> &mut Mine { loop {} } }
fn main() {}
