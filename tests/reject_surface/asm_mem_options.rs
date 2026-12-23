use std::arch::asm;
fn main() {
    unsafe { asm!("nop", options(nomem, readonly)); }
}
