// A raw place that is not read says nothing about what is at the same address afterwards.
struct W { a: u8, b: [u8; 11] }
fn f(k: u8) -> u8 { let a = [k; 3]; let x = [k; 11]; let q = unsafe { &raw const *(&raw const x as *const u64) }; let s = x; let y = x[1]; let r = &x; let z = r[2]; s[0] + y + z + a[0] + (q as usize == 0) as u8 }
fn g(k: u8) -> u8 { let w = W { a: k, b: [k; 11] }; let q = unsafe { &raw const *(&raw const w.b as *const u64) }; let s = w.b; let r = &w.b; s[0] + r[1] + (q as usize == 0) as u8 }
fn h(w: &W) -> u8 { let q = unsafe { &raw const *(&raw const w.b as *const u64) }; let s = w.b; let r = &w.b; s[0] + r[1] + (q as usize == 0) as u8 }
fn i(w: &mut W) -> u8 { let q = unsafe { &raw mut *(w as *mut W as *mut u64) }; w.a = 3; let r = &w.a; *r + (q as usize == 0) as u8 }
fn j(p: *const W) -> u8 { unsafe { let q = &raw const *(p as *const u128); let r = &(*p).a; *r + (*p).b[1] + (q as usize == 0) as u8 } }
fn main() { let mut a = [0u8; 40]; for o in 0..9 { let w = unsafe { &mut *(a.as_mut_ptr().add(o) as *mut W) }; w.a = 1; w.b = [2; 11]; println!("{} {} {} {} {}", f(o as u8), g(o as u8), h(w), i(w), j(w)); } }
