struct F<'a, 'b>(&'a u8, &'b u8); fn f<'a>(_: F<'a>) {} fn main() {}
