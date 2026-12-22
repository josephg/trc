extern "C" { fn putchar(c: i32) -> i32; } static Q: u8 = 65; const P: usize = unsafe { core::mem::transmute(&Q) }; fn main() { unsafe { putchar(*(P as *const u8) as i32); } }
