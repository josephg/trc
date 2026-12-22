// Names that the runtime of a target has too, in the crate and in its files.
extern "C" { fn putchar(c: i32) -> i32; }
mod __derust_rt; mod __derust_c;
fn smul(a: i32) -> i32 { a + 1 }
struct Iov; const BUF: i32 = 3; mod _x { pub fn flush() -> i32 { 4 } }
fn main() { let _i = Iov; let big = 3_000_000_000u64; unsafe { putchar(48 + smul(1)); putchar(48 + BUF); putchar(48 + _x::flush()); putchar(48 + __derust_rt::umul(1)); putchar(48 + __derust_c::out()); putchar(48 + (big * 3 / 3_000_000_000) as i32); } }
