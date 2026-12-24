// Nothing in a raw text names an operand.
fn main() { let x = 1u64; unsafe { core::arch::asm!("/* {} */", in(reg) x, options(raw)); } }
