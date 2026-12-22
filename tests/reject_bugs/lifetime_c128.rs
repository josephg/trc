struct R<'a>(&'a u8); struct T0<T>(T);
impl T0<u8> { const X: Option<R> = None; } fn main() {}
