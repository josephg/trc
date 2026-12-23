struct N { x: u32 }
#[unsafe(naked)]
pub extern "C" fn a(y: u32, N { x }: N) { std::arch::naked_asm!("ret") }
fn main() {}
