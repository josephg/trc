use std::arch::asm;
fn main() {
    let x: u64;
    unsafe { asm!("mov x99, 1", out("x99") x); }
    println!("{}", x);
}
