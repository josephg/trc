use std::arch::asm;
fn main() {
    unsafe { asm!("mov {}, {}", out(reg) _, const 1.5); }
}
