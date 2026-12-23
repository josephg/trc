use std::arch::naked_asm; #[unsafe(naked)] extern "C" fn f(a: u32) -> u32 { a + 1 } fn main() { f(1); }
