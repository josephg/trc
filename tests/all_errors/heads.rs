//! What an impl is for.
trait Named {}
struct Of<T>(T);
struct Plain;

impl Named for Of<Self> {}
impl Of<Self> {}
impl (Self, u8) {}
impl (u8, Plain) {}
impl<T> T {}
impl dyn Send {}
impl Vec<u8> {}

trait Yields: Iterator<Item = <Self as Yields>::Key> {
    type Key;
}
impl Yields for std::vec::IntoIter<i32> {
    type Key = u32;
}

fn main() {}
