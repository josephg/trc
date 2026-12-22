// malloc, free, realloc and calloc: blocks do not overlap, keep what is in them, are aligned, and are used again.
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; fn free(p: *mut u8); fn realloc(p: *mut u8, n: usize) -> *mut u8; fn calloc(n: usize, m: usize) -> *mut u8; }
fn num(n: u64) { if n >= 10 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
struct R(u64);
impl R { fn next(&mut self, n: u64) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % n) as usize } }
#[derive(Clone, Copy)] struct B { p: *mut u8, n: usize, v: u8 }
// Marks the first and last bytes and some between.
fn fill(b: B) { let mut i = 0; while i < b.n { unsafe { *b.p.add(i) = b.v; } i += if i < 24 || i + 40 > b.n { 1 } else { (b.n - i - 24) / 3 + 1 }; } }
fn check(b: B, n: usize) -> u64 { let mut i = 0; let mut bad = 0; while i < n { if unsafe { *b.p.add(i) } != b.v && (i < 24 || b.n == n && i + 1 == n) { bad += 1; } i += 1; if i == 24 && n > 48 { i = n - 1; } } bad }
fn size(r: &mut R) -> usize { let k = r.next(17); r.next(1 << k) + r.next(3) }
fn main() {
    let mut r = R(88172645463325252);
    let mut a = [B { p: 0 as *mut u8, n: 0, v: 0 }; 600];
    let (mut bad, mut total) = (0, 0u64);
    for round in 0..600000u64 {
        let i = r.next(600);
        let b = a[i];
        if b.p as usize != 0 {
            bad += check(b, b.n);
            if r.next(4) == 0 {
                let n = size(&mut r); let p = unsafe { realloc(b.p, n + 1) };
                let c = B { p, n: n + 1, v: b.v }; bad += check(B { p, n: 0, v: b.v }, (if n + 1 < b.n { n + 1 } else { b.n }).min_(24)); fill(c); a[i] = c; total += n as u64;
            } else { unsafe { free(b.p); } a[i].p = 0 as *mut u8; }
        } else {
            let n = size(&mut r); let zero = r.next(8) == 0;
            let p = unsafe { if zero { calloc(n, 1) } else { malloc(n) } };
            if p as usize == 0 || p as usize % if n > 8 { 16 } else { 8 } != 0 { // FreeBSD aligns 8 bytes and less to 8
                bad += 1000000; }
            if zero { bad += check(B { p, n, v: 0 }, n); }
            a[i] = B { p, n, v: (round % 251) as u8 + 1 }; fill(a[i]); total += n as u64;
        }
    }
    for i in 0..600 { if a[i].p as usize != 0 { bad += check(a[i], a[i].n); unsafe { free(a[i].p); } } }
    num(bad); unsafe { putchar(32); } num(total); unsafe { putchar(10);
        let p = calloc(usize::MAX / 2, 3); num(p as usize as u64); free(p); free(0 as *mut u8);
        let p = realloc(0 as *mut u8, 100); *p.add(99) = 7; let p = realloc(p, 100000); num(*p.add(99) as u64); free(p); putchar(10); }
}
trait M { fn min_(self, n: usize) -> usize; }
impl M for usize { fn min_(self, n: usize) -> usize { if self < n { self } else { n } } }
