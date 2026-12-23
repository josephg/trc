use std::arch::asm;
fn main() {
    let s = "nop";
    unsafe { asm!(s); }
}
