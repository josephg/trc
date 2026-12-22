struct R<'a>(&'a u8);
trait X { const Z: R; } fn main() {}
