// rustc: error[E0107]: enum takes 0 generic arguments but 1 generic argument was supplied
enum Opt { None, Some } fn main() { let x = Opt::None::<u16>; }
