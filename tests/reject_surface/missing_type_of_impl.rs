struct Thing(i8);
fn main() {
    impl std::ops::Deref for Thing { fn deref(&self) -> &i8 { &self.0 } } //~ ERROR
    let _x = *Thing(7);
}
