extern "C" { pub fn putchar(c: i32) -> i32; }
pub fn show(c: i32) { unsafe { putchar(c); } }
