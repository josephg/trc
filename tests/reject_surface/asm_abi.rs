use std::arch::asm;
fn main() {
    unsafe { asm!("nop", clobber_abi("D")); }
}
