extern "C" { fn exit(x: u32); } struct W<T>(T); impl<T> W<T> { const A: u32 = B; } const B: u32 = W::<i32>::A; static S: u32 = B; fn main() { unsafe { exit(S + 3) } }
