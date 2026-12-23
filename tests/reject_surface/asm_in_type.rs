use std::arch::asm;
fn main() {
    unsafe { asm!("mov {}, {}", out(reg) _, in(reg) vec![1]); }
}
