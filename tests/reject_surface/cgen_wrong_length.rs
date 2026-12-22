struct A<const N: usize>([u8; N]); fn main() { let a: A<3> = A([1, 2]); }
