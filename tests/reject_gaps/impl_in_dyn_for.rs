trait T<'a> { type A; } impl T<'_> for () { type A = (); } #[allow(unused)] fn f() -> Box<dyn for<'a> T<'a, A = impl Iterator<Item = &'a u8>>> { loop {} } fn main() {}
