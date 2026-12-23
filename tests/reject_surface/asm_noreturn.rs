use std::arch::asm;
fn main() {
    let x: u64;
    unsafe { asm!("b .", out(reg) x, options(noreturn)); }
}
