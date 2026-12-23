use std::arch::asm;
fn main() {
    unsafe { asm!("mov {a}, 1", a = out("x3") _); }
}
