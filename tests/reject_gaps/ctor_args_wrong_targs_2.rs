// rustc: error[E0308]: mismatched types
enum Opt<T> { None, Some(T) } fn main() { let x = Opt::Some::<u16>(1u8); }
