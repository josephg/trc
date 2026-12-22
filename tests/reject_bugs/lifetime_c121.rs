struct R<'a>(&'a u8);
impl<'a> R<'a> { fn g<'a>(&self) {} } fn main() {}
