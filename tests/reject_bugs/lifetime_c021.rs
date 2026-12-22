struct T0<T>(T);
fn f(x: T0<u8>) -> T0<&u8> { loop {} } fn main() {}
