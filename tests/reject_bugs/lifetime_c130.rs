struct R<'a>(&'a u8); struct T0<T>(T);
impl T0<R> { fn g() {} } fn main() {}
