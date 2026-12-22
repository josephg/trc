struct R<'a>(&'a u8); struct T0<T>(T);
enum Op<'a> { R(&'a u8), T0(T0<u8>), Op(R<'a>) } fn f(o: &Op) -> &u8 { loop {} } fn main() {}
