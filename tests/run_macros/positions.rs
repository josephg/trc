// The text of tokens behind a call and behind brackets that were open before it; also at the end of the file.
extern "C" { fn write(fd: i32, p: *const u8, n: usize) -> isize; }
fn out(s: &str) { let mut i = 0; let b = s.as_bytes(); while i < b.len() { unsafe { write(1, &b[i], 1); } i += 1; } unsafe { write(1, &10u8, 1); } }
macro_rules! text { ($($t:tt)*) => { out(stringify!($($t)*)) }; }
macro_rules! one { () => { 1 }; }
macro_rules! l { ($e:expr) => { if line!() == 10 { out(stringify!($e)) } else { out("wrong line") } }; }
fn main() {
    text!(a << (a & 3)); text!((b & (one!() * 2)) + (77 * (one![] + 0)) - 7);
    text!([(one!{} ^ 14) & 0x1F, { one!() } 5 'c'] 1_000u64 "s");
    l!((one!() << 2) & (5 & 3)); text!(one!() 3) }
