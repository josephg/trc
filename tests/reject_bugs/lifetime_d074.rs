struct T0<T>(T); trait G1<T> {}
impl<T> G1<T> for T0<u8> where T: Fn(&u8), T: G1<&u8> { } fn main() {}
