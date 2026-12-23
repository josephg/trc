use std::arch::asm;
fn main() {
    let x: u64;
    unsafe { asm!("mov {}, {}", out(reg) x); }
    println!("{}", x);
}
