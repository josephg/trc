trait Q { const N: u64; } impl Q for [u8; 2147483648] { const N: u64 = 1; } impl Q for [u8; 2147483649] { const N: u64 = 2; } impl Q for [u8; 8] { const N: u64 = 3; } impl Q for [u8; 0x8000_0008] { const N: u64 = 4; }
fn main() { println!("{} {} {}", <[u8; 2147483649] as Q>::N, <[u8; 8] as Q>::N, <[u8; 0x8000_0008] as Q>::N); }
