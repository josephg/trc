//@ a.rs
#![crate_type = "lib"]
#![crate_name = "a"]
// Names for the linker, across crates in both directions, and layouts by repr.
#[no_mangle] pub extern "C" fn from_a(x: i32) -> i32 { x + 1 }
#[export_name = "other"] pub extern "C" fn named(x: i32) -> i32 { x * 2 }
extern "C" { fn from_a_too(x: i32) -> i32; #[link_name = "abs"] fn magnitude(x: i32) -> i32; }
#[export_name = "from_a_too"] extern "C" fn hidden(x: i32) -> i32 { x - 1 }
pub fn all(x: i32) -> i32 { unsafe { from_a_too(x) + magnitude(x) } }
pub fn ptr() -> unsafe extern "C" fn(i32) -> i32 { from_a_too }
#[repr(C, packed)] #[derive(Clone, Copy)] pub struct P { pub a: u8, pub b: u32 }
#[repr(u8)] #[derive(Clone, Copy)] pub enum E { A = 7, B, C = N }
pub const N: u8 = 200;
//@ main.rs: a io
extern "C" { fn from_a(x: i32) -> i32; fn other(x: i32) -> i32; #[link_name = "from_a"] fn again(x: i32) -> i32; fn labs(x: isize) -> isize; }
fn main() {
    unsafe { io::n(from_a(1) as i64); io::n(other(5) as i64); io::n(again(6) as i64); io::n(labs(-9) as i64); io::n((a::ptr())(3) as i64); }
    let f: unsafe extern "C" fn(i32) -> i32 = other;
    io::n(unsafe { f(50) } as i64);
    io::n(a::all(-4) as i64);
    let p = a::P { a: 1, b: 70000 };
    let b = p.b;
    io::n(b as i64 + p.a as i64);
    io::n(a::E::B as i64); io::n(a::E::C as i64);
    io::n(a::named(1) as i64);
}
//@ expected
2
10
7
9
2
100
-1
70001
8
200
2
