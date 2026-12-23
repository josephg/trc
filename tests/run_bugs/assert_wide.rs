// What `assert_eq!` keeps of 128 bits is two words of 64, also where an address has 32.
fn main() { let k = std::hint::black_box(2u32); assert_eq!(1u128 << k, 4); assert_eq!(-1i128 << (k + 70), -(1 << 72), "k {k}"); assert_ne!(1u128 << 100 >> k, 1 << k); let a = 1u128 << 90 << k; assert_eq!(a, (a >> 1) << 1); println!("{a}"); }
