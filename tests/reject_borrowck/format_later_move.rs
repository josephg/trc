// E0505
fn main() { let b = B(1); println!("{:?} {:?}", b.r(), b.d()); } struct B(u8); impl B { fn r(&self) -> &u8 { &self.0 } fn d(self) -> u8 { 1 } } //~ ERROR
