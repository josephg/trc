struct A<const N: usize>; fn f<'a>(_: &'a u8) -> A<{ let _: &'a u8; 1 }> { A } fn main() {}
