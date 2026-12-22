fn g() -> impl Fn(u8) -> u8 { |x| x } fn main() { g()(1, 2); }
