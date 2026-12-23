use std::arch::asm;
fn main() {
    let x: String;
    unsafe { asm!("mov {}, 1", out(reg) x); }
    println!("{}", x);
}
