use std::arch::naked_asm; extern "C" fn f() { naked_asm!("ret") } fn main() { f(); }
