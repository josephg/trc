// Names that glibc has in a static part (see `PARTS` in elf.rs), and one newer than 2.17.
extern "C" { fn putchar(c: i32) -> i32; fn atexit(f: extern "C" fn()) -> i32; fn at_quick_exit(f: extern "C" fn()) -> i32; fn quick_exit(c: i32) -> !;
 fn stat(p: *const u8, b: *mut u64) -> i32; fn lstat64(p: *const u8, b: *mut u64) -> i32; fn fstat(f: i32, b: *mut u64) -> i32; fn fstatat64(d: i32, p: *const u8, b: *mut u64, f: i32) -> i32;
 fn getrandom(p: *mut u8, n: usize, f: u32) -> isize; fn pthread_atfork(a: extern "C" fn(), b: extern "C" fn(), c: extern "C" fn()) -> i32; fn fork() -> i32; fn waitpid(p: i32, s: *mut i32, f: i32) -> i32; fn fflush(f: *mut u8) -> i32; }
fn num(n: u64) { if n >= 10 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
extern "C" fn bye() { num(1); } extern "C" fn quick() { num(2); unsafe { putchar(10); fflush(0 as *mut u8); } } extern "C" fn pre() { num(7); unsafe { fflush(0 as *mut u8); } } extern "C" fn par() { unsafe { waitpid(-1, 0 as *mut i32, 0); } num(8); } extern "C" fn chi() { num(9); }
fn main() { unsafe { let p = b"/etc/passwd\0" as *const [u8; 12] as *const u8; let mut b = [0u64; 40]; let q = &mut b as *mut [u64; 40] as *mut u64;
 let mut k = [0u64; 4]; k[0] = (stat(p, q) == 0) as u64; let s = b[6]; k[1] = (lstat64(p, q) == 0 && b[6] == s) as u64; k[2] = (fstat(99, q) == -1) as u64; b[6] = 0; k[3] = (fstatat64(-100, p, q, 0) == 0 && b[6] == s) as u64; for i in 0..4 { num(k[i]); }
 num((s > 0) as u64); let mut r = [0u8; 8]; num(getrandom(&mut r as *mut [u8; 8] as *mut u8, 8, 0) as u64);
 atexit(bye); at_quick_exit(quick); pthread_atfork(pre, par, chi); let c = fork(); if c == 0 { fflush(0 as *mut u8); quick_exit(0); } waitpid(c, 0 as *mut i32, 0); num(5); quick_exit(3); } }
