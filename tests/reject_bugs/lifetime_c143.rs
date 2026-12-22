struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; }
impl<T: Tr> Ge for T0<T> { type N = u8; } fn main() {}
