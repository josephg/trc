use std::arch::asm;
fn main() {
    unsafe { asm!("nop", options(pure)); }
}
