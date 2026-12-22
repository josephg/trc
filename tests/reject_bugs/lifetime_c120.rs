struct R<'a>(&'a u8);
impl<'a> R<'a> { fn g(self: Self) -> &u8 { self.0 } } fn main() {}
