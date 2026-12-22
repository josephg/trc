trait T<'a> {} fn f<'a, X: T<'a, 'a>>(_: X) {} fn main() {}
