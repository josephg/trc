trait K {
    fn k(&self) {}
}
impl<T> K for T {}
fn main() {
    <str as K>::k("x");
}
