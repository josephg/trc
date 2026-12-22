fn f(x: u8) -> impl Iterator<Item = &u8> { [&1].into_iter() } fn main() {}
