#[inline]
#[allow(unused)]
#[unsafe(naked)]
pub extern "C" fn a() { std::arch::naked_asm!("ret") }
fn main() {}
