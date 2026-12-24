// Without std, with a handler for panics of its own.
#![no_std]
#![no_main]
use core::fmt::Write;
struct Sum(u32);
impl Write for Sum { fn write_str(&mut self, s: &str) -> core::fmt::Result { for b in s.bytes() { self.0 = self.0.wrapping_mul(31).wrapping_add(b as u32); } Ok(()) } }
#[panic_handler] fn handler(i: &core::panic::PanicInfo) -> ! { let mut s = Sum(0); let _ = write!(s, "{}", i.message()); if s.0 == 0 { loop {} } core::arch::wasm32::unreachable() }
#[no_mangle] pub extern "C" fn main(_: i32, _: i32) -> i32 { let mut s = Sum(7); let _ = write!(s, "{:?} {}", [1, 2, 3], 2.5); s.0 as i32 }
#[no_mangle] pub extern "C" fn panics(n: usize) -> i32 { [1, 2, 3][n] }
