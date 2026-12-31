struct Thing(i8);
impl std::ops::Deref for Thing { fn deref(&self) -> &i8 { &self.0 } } //~ ERROR E0046
fn main() { let _x = *Thing(7); }
