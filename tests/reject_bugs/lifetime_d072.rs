struct T0<T>(T); trait G1<T> {}
impl G1<fn() -> &u8> for T0<&u8> {} fn main() {}
