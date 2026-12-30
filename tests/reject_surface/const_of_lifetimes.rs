struct A<const N: usize>;
fn braces<const N: usize>() -> A<{ { N } }> { A } //~ ERROR
fn of_result<'a>(_: &'a u8) -> A<{ let _: &'a u8; 1 }> { A } //~ ERROR
struct InField<'a>(&'a u8, [u8; std::mem::size_of::<&'a u8>()]); //~ ERROR
fn in_where<'a>(_: &'a u8) where [(); { let _: &'a (); 0 }]: Sized {} //~ ERROR
fn main() {}
