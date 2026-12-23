use std::arch::naked_asm; #[unsafe(naked)] extern "C" fn f(a: u32) { naked_asm!("/* {} */", in(reg) a) } fn main() { f(1); }
