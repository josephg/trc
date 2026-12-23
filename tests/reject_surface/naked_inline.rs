#[inline] fn f() {} use std::arch::naked_asm; #[unsafe(naked)] #[inline] extern "C" fn g() { naked_asm!("ret") } fn main() { f(); g(); }
