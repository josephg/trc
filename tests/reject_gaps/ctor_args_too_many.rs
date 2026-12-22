// rustc: error[E0107]: enum takes 1 generic argument but 2 generic arguments were supplied
enum Opt<T> { None, Some(T) } fn main() { let x = Opt::None::<u16, u8>; }
