// rustc: error[E0606]: casting `&mut u16` as `*mut i32` is invalid
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
fn main() { let x = 300i64; let a: u8 = x as _; say(a as i64); let b = 4u8 + x as u8; let c = &x as *const _; say(unsafe { *c }); let mut z = 5u16; let d: *mut u16 = &mut z as *mut _; unsafe { *d = 6; } say(z as i64); let e = [1u8, 2]; let f = &e as *const _ as *const u8; say(unsafe { *f } as i64); let g: *const u16 = &e as *const [u8; 2] as *const _; let h: usize = b as _; say(h as i64); let i: &[_] = &e as &[_]; say(i.len() as i64); }
