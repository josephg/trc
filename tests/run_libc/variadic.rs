// Variadic extern fns: `snprintf`, `printf`, `sscanf`, with many arguments of all kinds.
use std::ffi::{c_char, c_int, c_double, c_void};
extern "C" {
    fn printf(f: *const c_char, ...) -> c_int;
    fn snprintf(s: *mut c_char, n: usize, f: *const c_char, ...) -> c_int;
    fn sscanf(s: *const c_char, f: *const c_char, ...,) -> c_int;
    fn puts(s: *const c_char) -> c_int;
    fn fflush(f: *mut c_void) -> c_int;
}
const fn c(s: &str) -> *const c_char { s.as_bytes().as_ptr() as *const c_char }
static HI: &[u8] = b"static\0";
struct P { x: i64, y: f64 }
fn show(l: &mut [u8; 200]) { unsafe { puts(l.as_ptr() as *const c_char); } }
fn f(x: i32) -> i32 { x * 2 }
fn generic<T: Copy + Into<i64>>(b: &mut [u8; 200], x: T) -> i32 { let y: i64 = x.into(); unsafe { snprintf(b.as_mut_ptr() as *mut c_char, 200, c("<%lld>\0"), y) } }
fn stop(k: i32) -> i32 { unsafe { printf(c("%d %d\n\0"), k, if k > 1 { return k; } else { k + 1 }) } }
fn main() {
    let mut b = [0u8; 200];
    let p = b.as_mut_ptr() as *mut c_char;
    let v = P { x: -5, y: 2.25 };
    unsafe {
        let n = snprintf(p, 200, c("%d %u %lld %llu %.3f %s %c %zu\0"), -1, 4000000000u32, i64::MIN, u64::MAX, 1.5, HI.as_ptr(), 'x', 77usize); show(&mut b);
        printf(c("%d\n\0"), n);
        // More than there are registers of each kind.
        snprintf(p, 200, c("%d %d %d %d %d %d %d %d %d\0"), 1, 2, 3, 4, 5, 6, 7, 8, 9); show(&mut b);
        snprintf(p, 200, c("%.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f %d\0"), 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.5, 11); show(&mut b);
        snprintf(p, 200, c("%d %.2f %d %.2f %lld %.2f %d %.2f %lld %.2f\0"), 1, 0.25, 2, v.y, v.x, -v.y, f(4), v.y * 2.0, 1i64 << 40, c_double::from(0.5f32)); show(&mut b);
        // The value of one argument is another such call.
        printf(c("%d|%s|%d\n\0"), snprintf(p, 200, c("in%d\0"), 3), p, snprintf(p, 200, c("out%d\0"), 4));
        assert!(snprintf(p, 200, c("none\0")) == 4); show(&mut b);
        let (mut i, mut d, mut s) = (0i32, 0f64, 0i16);
        assert!(sscanf(c("12 3.5 -7\0"), c("%d %lf %hd\0"), &mut i, &raw mut d, &mut s as *mut i16) == 3 && i == 12 && d == 3.5 && s == -7);
        let k = 7; let l: i64 = k; printf(c("%lld %d %p\n\0"), k, (l == 7) as c_int, std::ptr::null::<u8>() as usize);
        #[allow(unused_must_use)] { let t = [1i32, 2]; for x in 0..2usize { printf(c("%d,\0"), t[x]); } }
        printf(c("%d %d\n\0"), #[allow(unused_parens)] (1), 2,);
    }
    generic(&mut b, 5i32); show(&mut b); generic(&mut b, -6i64); show(&mut b);
    stop(1); stop(2);
    let g = |n: i32| unsafe { printf(c("%d %.1f\n\0"), n, n as f64) }; g(3);
    unsafe { fflush(std::ptr::null_mut()); }
}
