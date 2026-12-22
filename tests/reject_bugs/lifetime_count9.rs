struct F<'a>(&'a u8); mod m { pub struct F(u8); fn g<'a>(_: super::F<'a>) {} fn h<'a>(_: F<'a>) {} } fn main() {}
