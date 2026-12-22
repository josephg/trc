type A<'a> = &'a u8; fn f<'a>(_: A<'a, 'a>) {} fn main() {}
