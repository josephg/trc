#[unsafe(naked)] unsafe extern "custom" fn f() { core::arch::naked_asm!("ret") }
fn main() { let p = f as unsafe extern "custom" fn(); unsafe { p() } } //~ ERROR
