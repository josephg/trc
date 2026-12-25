// E0382: an own `Deref` needs all of the value, also the part that was moved.
use std::ops::Deref;
struct NotCopy {
    inner: bool,
}
struct Foo {
    first: NotCopy,
    second: NotCopy,
}
impl Deref for Foo {
    type Target = NotCopy;
    fn deref(&self) -> &NotCopy {
        &self.second
    }
}
fn main() {
    let val = Foo { first: NotCopy { inner: true }, second: NotCopy { inner: false } };
    let _moved = val.first;
    val.inner; //~ ERROR
}
