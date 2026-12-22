// E0117
fn num(n: usize) { let _ = n; }
impl PartialEq for dyn Iterator<Item = u8> { fn eq(&self, o: &Self) -> bool { true } } fn main() {}
