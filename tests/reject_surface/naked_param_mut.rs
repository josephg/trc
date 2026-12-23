struct N { x: u32 }
#[unsafe(naked)]
pub extern "C" fn a(mut y: u32) { std::arch::naked_asm!("ret") }
fn main() {}
