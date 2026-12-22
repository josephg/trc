// What FreeBSD has its own way of: `environ` and `__progname` live in the program (see `FREEBSD` in elf.rs), errno, versions of symbols, threads in a library of
// their own, the end of the program. rustc cannot make this program elsewhere, so what it prints stands at the end.
use std::hint::black_box;
type Cmp = extern "C" fn(*const i32, *const i32, *mut i32) -> i32; type OldCmp = extern "C" fn(*mut i32, *const i32, *const i32) -> i32;
extern "C" { fn putchar(c: i32) -> i32; static environ: *const *const u8; static __stdoutp: *mut u8; fn fflush(f: *mut u8) -> i32; fn fputc(c: i32, f: *mut u8) -> i32; fn getprogname() -> *const u8; fn getenv(n: *const u8) -> *const u8;
 fn strlen(p: *const u8) -> usize; fn __error() -> *mut i32; fn close(f: i32) -> i32; fn stat(p: *const u8, b: *mut u16) -> i32; fn atexit(f: extern "C" fn()) -> i32; fn fork() -> i32; fn waitpid(p: i32, s: *mut i32, f: i32) -> i32; fn _exit(c: i32) -> !;
 fn pthread_create(t: *mut usize, a: *const u8, f: extern "C" fn(*mut i32) -> *mut i32, x: *mut i32) -> i32; fn pthread_join(t: usize, r: *mut *mut i32) -> i32;
 // The order of the arguments changed with 14.0. The old one is `qsort_r@FBSD_1.0`, as the crate libc asks for it.
 fn qsort_r(b: *mut i32, n: usize, s: usize, f: Cmp, x: *mut i32); #[link_name = "qsort_r@FBSD_1.0"] fn qsort_old(b: *mut i32, n: usize, s: usize, x: *mut i32, f: OldCmp); }
fn num(n: u64) { if n >= 10 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn line(n: u64) { num(n); unsafe { putchar(10); } }
extern "C" fn up(a: *const i32, b: *const i32, x: *mut i32) -> i32 { unsafe { *x += 1; *a - *b } }
extern "C" fn down(x: *mut i32, a: *const i32, b: *const i32) -> i32 { unsafe { *x += 1; *b - *a } }
extern "C" fn bye() { line(99); }
extern "C" fn work(x: *mut i32) -> *mut i32 { unsafe { *x += 1; *__error() = 7; x } }
fn main() { unsafe {
    line(cfg!(all(target_os = "freebsd", unix, target_family = "unix", target_env = "", target_vendor = "unknown", target_arch = "x86_64")) as u64);
    line((!environ.is_null() && !getenv(b"HOME\0".as_ptr()).is_null()) as u64); line((strlen(getprogname()) > 0) as u64);
    line((close(-1) == -1) as u64 + *__error() as u64); // EBADF
    let mut b = [0u16; 200]; line((stat(b"/\0".as_ptr(), b.as_mut_ptr()) == 0) as u64); line((b[12] >> 12) as u64); // a directory, where `st_mode` is since 12.0
    let mut a = [3, 1, 2]; let (mut n, mut m) = (0, 0);
    qsort_r(a.as_mut_ptr(), 3, 4, up, &mut n); for x in a { num(x as u64); } line((n > 1) as u64);
    qsort_old(a.as_mut_ptr(), 3, 4, &mut m, down); for x in a { num(x as u64); } line((m > 1) as u64);
    let (mut t, mut r, mut v) = (0, 0 as *mut i32, 41); *__error() = 5;
    line(pthread_create(&mut t, 0 as *const u8, work, &mut v) as u64); pthread_join(t, &mut r); line(*r as u64); line(*__error() as u64);
    fputc(33, __stdoutp); fputc(10, __stdoutp); fflush(__stdoutp); atexit(bye);
    let c = fork(); if c == 0 { _exit(3); } let mut s = 0; waitpid(c, &mut s, 0); line((s >> 8) as u64);
    let z = [1u8, 2]; let i: usize = black_box(5); line(z[i] as u64); // ends with 101, and still writes and calls what is due
} }
//= 1
//= 1
//= 1
//= 10
//= 1
//= 4
//= 1231
//= 3211
//= 0
//= 42
//= 5
//= !
//= 3
//= 99
//= exit 101
