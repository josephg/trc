// rustc: error[E0109]: type arguments are not allowed on unit variant `None`
enum Opt<T> { None, Some(T) } fn main() { let x = Opt::<u8>::None::<u16>; }
