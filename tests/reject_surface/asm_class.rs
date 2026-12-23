use std::arch::asm;
fn main() {
    let x: u64;
    unsafe { asm!("mov {}, 1", out(nowhere) x); }
    println!("{}", x);
}
