fn f<'a>(_: &'a i32) -> impl Sized + use<U, 'a> {} fn main() { f(&1); }
