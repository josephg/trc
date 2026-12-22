// C fns that take or return structs, or call back.
#[repr(C)] #[derive(Clone, Copy)] struct Div { q: i32, r: i32 }
#[repr(C)] #[derive(Clone, Copy)] struct Ldiv { q: i64, r: i64 }
extern "C" {
    fn putchar(c: i32) -> i32;
    fn div(a: i32, b: i32) -> Div;
    fn ldiv(a: i64, b: i64) -> Ldiv;
    fn qsort(p: *mut u8, n: usize, z: usize, f: extern "C" fn(*const u8, *const u8) -> i32);
    fn bsearch(k: *const u8, p: *const u8, n: usize, z: usize, f: extern "C" fn(*const Div, *const Div) -> i32) -> *const u8;
    fn atexit(f: extern "C" fn()) -> i32;
    fn abs(n: i32) -> i32;
    fn toupper(n: i32) -> i32;
}
fn num(n: i64) { if n < 0 { unsafe { putchar(45); } return num(-n); } if n >= 10 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn say(n: i64) { num(n); unsafe { putchar(32); } }
extern "C" fn cmp(a: *const u8, b: *const u8) -> i32 { let (a, b) = unsafe { (*(a as *const Div), *(b as *const Div)) }; if a.q < b.q { -1 } else { (a.q > b.q) as i32 } }
extern "C" fn by_r(a: *const Div, b: *const Div) -> i32 { unsafe { (*a).r - (*b).r } }
extern "C" fn bye() { say(99); unsafe { putchar(10); } }
fn apply(f: unsafe extern "C" fn(i32) -> i32, n: i32) -> i32 { unsafe { f(n) } }
fn main() {
    unsafe {
        atexit(bye);
        let d = div(-17, 5); say(d.q as i64); say(d.r as i64);
        let l = ldiv(6510, 100); putchar(l.q as i32); putchar(l.r as i32);
        let mut a = [Div { q: 0, r: 0 }; 40];
        for i in 0..40 { a[i] = div((i as i32 * 7919) % 641 - 300, 7); a[i].r = 0; }
        qsort(&mut a as *mut [Div; 40] as *mut u8, 40, 8, cmp);
        for i in 0..40 { a[i].r = i as i32; say(a[i].q as i64); }
        let k = Div { q: 0, r: 23 };
        let p = bsearch(&k as *const Div as *const u8, &a as *const [Div; 40] as *const u8, 40, 8, by_r) as *const Div;
        say((*p).q as i64 - a[23].q as i64); say((*p).r as i64);
    }
    say(apply(abs, -5) as i64); say(apply(toupper, 97) as i64);
}
