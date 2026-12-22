struct R<'a>(&'a u8);
impl<'a> R<'a> { fn g<'b>(&self, x: &'b u8) -> &'c u8 { loop {} } } fn main() {}
