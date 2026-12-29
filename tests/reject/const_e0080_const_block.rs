fn g<const N: usize>() -> usize { const { assert!(N > 3, "too small"); N * 2 } }
fn main() { println!("{}", g::<4>()); println!("{}", g::<2>()); }
