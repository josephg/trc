use std::arch::asm;
fn main() {
    let x: u64;
    asm!("mov {}, 1", out(reg) x);
    println!("{}", x);
}
