fn main() { let x = 3; unsafe { std::arch::asm!("/* {} */", sym x); } }
