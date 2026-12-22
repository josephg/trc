struct F(u8); struct G<'a, T: Fn(F<'a>)>(&'a T); fn main() {}
