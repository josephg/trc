#[unsafe(naked)] unsafe extern "custom" fn f(_: i32) { core::arch::naked_asm!("ret") } //~ ERROR
fn main() {}
