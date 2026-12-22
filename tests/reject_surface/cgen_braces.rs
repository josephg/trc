struct A<const N: usize>; fn foo<const N: usize>() -> A<{ { N } }> { A } fn main() {}
