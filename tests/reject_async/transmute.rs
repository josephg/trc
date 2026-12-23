async fn a() -> u32 { unsafe { std::mem::transmute(1u64) } } fn main() { let f = a(); }
