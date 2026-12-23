use std::arch::naked_asm; #[unsafe(naked)] extern "C" fn f() { naked_asm!("", options(nomem)) } fn main() { f(); }
