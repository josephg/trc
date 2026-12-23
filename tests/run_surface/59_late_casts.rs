// `x as _`, where what comes later says which type that is.
#![allow(dead_code, unused, incomplete_features)]
mod a {
    use std::mem::MaybeUninit;
    pub fn main() { let mut a = [1u8, 2, 3]; let p = &mut a[..] as *mut [u8] as *mut _; let q: *mut u8 = p; assert!(unsafe { *q } == 1); let p2: *const u8 = &a[1..] as *const [u8] as *const _; assert!(unsafe { *p2 } == 2);
     let r = &mut a[..] as *mut _; let s: *mut [u8] = r; assert!(unsafe { (&*s).len() } == 3); let t = &mut a as *mut _ as *mut u8; assert!(unsafe { *t } == 1); }
}
mod b {
    fn f(x: u16) -> (usize, &'static [u8]) { let n = (x >> 11) as _; let m = 300u32 as _; let m2: u8 = m; (n, if m2 == 44 { b"a" } else { b"" }) }
    fn g(x: i32) -> f32 { let y = x as _; let z = 1.5f64 as _; let s: [f32; 2] = [y, z]; s[0] + s[1] }
    fn h(x: i8) -> u128 { let y = x as _; let z: u128 = y; z }
    fn k(p: *const u8, q: *const u8) -> usize { let len = unsafe { p.offset_from(q) } as _; if len > 3 { return 0; } len }
    fn b(x: bool) -> i64 { let y = x as _; let v: [i64; 2] = [y, 2]; v[0] }
    pub fn main() { assert!(f(0xffff) == (31, b"a")); assert!(g(-2) == -0.5); assert!(h(-1) == u128::MAX); let a = [0u8; 9]; assert!(k(&a[3], &a[1]) == 2 && b(true) == 1); }
}
fn main() { a::main(); b::main(); }
