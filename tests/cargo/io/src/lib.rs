extern "C" { fn putchar(c: i32) -> i32; }
pub fn s(t: &str) { let mut i = 0; while i < t.len() { unsafe { putchar(t.as_bytes()[i] as i32); } i += 1; } }
fn d(x: u64) { if x >= 10 { d(x / 10); } unsafe { putchar(48 + (x % 10) as i32); } }
pub fn n(x: i64) { if x < 0 { s("-"); } d(if x < 0 { x.wrapping_neg() as u64 } else { x as u64 }); s("\n"); }
