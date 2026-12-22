trait T<'a> {} impl<'a> T<'a, 'a> for u8 {} fn main() {}
