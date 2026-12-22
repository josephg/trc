struct A<const N: usize>([u8; N]); fn main() { let a: A<u8> = A([1, 2]); }
