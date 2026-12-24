trait T<'a> { type A; } impl T<'_> for () { type A = (); } fn f() -> impl for<'a> T<'a, A = impl Sized + 'a> {} fn main() { f(); }
