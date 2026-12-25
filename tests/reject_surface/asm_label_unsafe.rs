// The block of a `label` is no part of the `unsafe` block around the `asm!`.
unsafe fn risky() {}
fn main() { unsafe { std::arch::asm!("/* {} */", label { risky() }) } } //~ ERROR is unsafe and requires unsafe function or block
