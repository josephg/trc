use std::arch::asm;
fn main() {
    let (x, y): (u64, u64);
    unsafe { asm!("mov x3, 1", out("x3") x, out("x3") y); }
    println!("{} {}", x, y);
}
