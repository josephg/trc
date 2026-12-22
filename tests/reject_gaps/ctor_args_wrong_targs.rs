// rustc: error[E0308]: mismatched types
enum Opt<T> { None, Some(T) } fn main() { let x: Opt<u8> = Opt::None::<u16>; }
