use std::arch::asm;
fn main() {
    let x: u64;
    unsafe { asm!("mov {}, 1", out(reg) x, clobber_abi("C")); }
    println!("{}", x);
}
