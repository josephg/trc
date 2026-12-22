// Statics of `extern` blocks: of the C library, and of this program under a name of its own.
#[cfg(any(target_os = "macos", target_os = "freebsd"))] extern "C" { #[link_name = "__stdoutp"] static mut OUT: *mut u8; }
#[cfg(target_os = "linux")] extern "C" { #[link_name = "stdout"] static mut OUT: *mut u8; }
extern "C" { fn fputc(c: i32, f: *mut u8) -> i32; fn putchar(c: i32) -> i32; static mut optind: i32; pub static opterr: i32; static UNUSED_AND_NOWHERE: [i64; 3]; }
fn w(n: i64) { if n > 9 { w(n / 10); } unsafe { fputc(48 + (n % 10) as i32, OUT); } }
unsafe fn opterr_set(x: i32) { *(&raw const opterr as *mut i32) = x; }
fn sp(n: i64) { w(n); unsafe { putchar(32); } }
#[no_mangle] pub static MINE: [i64; 3] = [7, 8, 9];
#[no_mangle] static mut COUNT: P = P { a: 1, b: &MINE[1] };
#[export_name = "other name"] static NAMED: u8 = 200;
struct P { a: i64, b: &'static i64 }
mod m { extern "C" { pub static MINE: [i64; 3]; pub static mut COUNT: super::P; #[link_name = "other name"] pub static X: u8; } }
fn again<T>(t: T) -> (T, i64) { unsafe { optind += 1; (t, optind as i64) } }
// Their addresses in constants.
struct A(*const i32); static mut ERR: A = A(&raw const opterr); static TWO: (i64, &i32) = (4, unsafe { &opterr }); const C: &i32 = unsafe { &opterr }; const CP: *const [i64; 3] = &raw const m::MINE;
static mut BYTE: B = B(unsafe { (&raw const opterr as *const u8).add(1) }); struct B(*const u8);
unsafe extern "C" { safe fn abs(x: i32) -> i32; pub unsafe fn labs(x: i64) -> i64; safe static mut optopt: i32; }
fn main() {
    unsafe {
        sp(opterr as i64); optind = 41; let r = &raw mut optind; *r += 1; sp(optind as i64); let q = &optind; sp(*q as i64);
        sp(again(1u8).1 + again(again::<i64>).0(3).1);
        sp(m::MINE[2]); m::COUNT.a += 5; sp(COUNT.a + *m::COUNT.b); COUNT.b = &m::MINE[0]; sp(*m::COUNT.b); sp(m::X as i64);
        sp((&raw const m::MINE == &raw const MINE) as i64);
        opterr_set(3); sp(*ERR.0 as i64 + TWO.0 + *TWO.1 as i64 + *C as i64 + (*CP)[1]); sp(*BYTE.0 as i64 + BYTE.0 as i64 - ERR.0 as i64); optopt = 9; sp(abs(-4) as i64 + labs(-5) + optopt as i64);
        let mut i = 0; while i < 3 { i += 1; optind = i; if i == 2 { continue; } sp(optind as i64); }
    }
}
