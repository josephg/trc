trait Tr<'a> {}
fn f(x: impl Tr<'_>) -> &u8 { loop {} } fn main() {}
