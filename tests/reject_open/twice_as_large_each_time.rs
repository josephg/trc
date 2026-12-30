trait Foo {
    fn recurse(&self);
}
impl<T> Foo for T {
    fn recurse(&self) { //~ ERROR
        (self, self).recurse();
    }
}
fn main() {
    ().recurse();
}
