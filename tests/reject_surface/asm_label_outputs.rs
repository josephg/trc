// Stable are only labels without outputs.
fn main() { let _x: u64; unsafe { std::arch::asm!("/* {} {} */", out(reg) _x, label { }) } } //~ ERROR using both label and output operands for inline assembly is unstable
