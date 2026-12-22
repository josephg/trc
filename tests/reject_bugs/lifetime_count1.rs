struct F<'a>(&'a u8); fn f<'a>(_: F<'a, 'a>) {} fn main() {}
