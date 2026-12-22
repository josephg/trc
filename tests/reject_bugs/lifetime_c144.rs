struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; }
impl<T> Ge for T0<T> where T: Tr<'b> { type N = u8; } fn main() {}
