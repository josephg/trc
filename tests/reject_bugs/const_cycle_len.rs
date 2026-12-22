extern "C" { fn exit(x: u32); } struct W<T>(T); impl<T> W<T> { const A: u32 = N as u32; } const N: usize = [0u8; W::<i32>::A as usize].len(); fn main() { unsafe { exit(N as u32 + 3) } }
