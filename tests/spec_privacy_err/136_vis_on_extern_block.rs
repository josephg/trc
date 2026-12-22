// E0449: `pub` on an `extern` block
pub extern "C" { fn abs(x: i32) -> i32; } //~
fn main() { unsafe { abs(1); } }
