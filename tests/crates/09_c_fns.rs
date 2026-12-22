//@ a.rs
extern "C" { fn putchar(c: i32) -> i32; pub fn abs(x: i32) -> i32; }
pub fn put(c: u8) { unsafe { putchar(c as i32); } }
pub extern "C" fn cb(x: i32) -> i32 { x * 3 }
pub fn apply(f: extern "C" fn(i32) -> i32, x: i32) -> i32 { f(x) }
#[inline] pub fn neg<T>(_: T) -> i32 { unsafe { abs(-9) } }
pub static CB: extern "C" fn(i32) -> i32 = cb;
pub static ABS: unsafe extern "C" fn(i32) -> i32 = abs;
//@ main.rs: a io
extern "C" { fn putchar(c: i32) -> i32; }
extern "C" fn mine(x: i32) -> i32 { x + 1 }
fn main() {
    a::put(b'x'); unsafe { putchar(10); io::n(a::abs(-4) as i64); io::n((a::ABS)(-6) as i64); }
    io::n(a::apply(mine, 1) as i64); io::n(a::apply(a::cb, 2) as i64); io::n((a::CB)(3) as i64); io::n(a::neg(0u8) as i64);
}
//@ expected
x
4
6
2
6
9
9
