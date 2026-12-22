// rustc: error[E0109]: type arguments are not allowed on this type
enum Opt<T> { None, Some(T) } type O = Opt<u8>; fn main() { let x = O::None::<u8>; }
