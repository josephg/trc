use std::arch::naked_asm; #[naked] extern "C" fn f() { naked_asm!("ret") } fn main() { f(); }
