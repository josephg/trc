struct R<'a>(&'a u8);
impl R<'_> { fn g(&self) { let x: &'a u8 = self.0; } } fn main() {}
