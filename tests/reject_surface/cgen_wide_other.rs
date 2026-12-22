struct A<const N: u128>; fn main() { let _: A<5> = A::<18446744073709551621>; }
