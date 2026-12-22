mod m { pub struct M<'a>(pub &'a u8); pub struct P; } fn f() -> m::M { loop {} } fn main() {}
