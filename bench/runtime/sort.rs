//! Generic quicksort, insertion sort and a heap, with closures that compare; then binary search.
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; }
static mut SIZE: usize = 1500000;
/// The size of the work, read so that no compiler knows it.
fn size() -> usize { unsafe { core::ptr::read_volatile(&raw const SIZE) } }
/// Memory that stays: `n` copies of `v`.
#[allow(dead_code)]
fn slice<T: Copy>(n: usize, v: T) -> &'static mut [T] {
    unsafe { let p = malloc(n * core::mem::size_of::<T>()) as *mut T; let mut i = 0; while i < n { p.add(i).write(v); i += 1; } core::slice::from_raw_parts_mut(p, n) }
}
fn show(n: u64) { if n > 9 { show(n / 10); } unsafe { putchar((b'0' + (n % 10) as u8) as i32); } }
/// A small random generator (xorshift).
#[allow(dead_code)]
struct Rng { s: u64 }
#[allow(dead_code)]
impl Rng {
    fn next(&mut self) -> u64 { self.s ^= self.s << 13; self.s ^= self.s >> 7; self.s ^= self.s << 17; self.s }
    fn float(&mut self) -> f64 { (self.next() >> 11) as f64 / 9007199254740992.0 }
}

fn insertion<T: Copy, F: Fn(&T, &T) -> bool>(v: &mut [T], less: &F) {
    for i in 1..v.len() {
        let x = v[i];
        let mut j = i;
        while j > 0 && less(&x, &v[j - 1]) { v[j] = v[j - 1]; j -= 1; }
        v[j] = x;
    }
}
fn quick<T: Copy, F: Fn(&T, &T) -> bool>(v: &mut [T], less: &F) {
    if v.len() <= 16 { return insertion(v, less); }
    let (a, b, c) = (v[0], v[v.len() / 2], v[v.len() - 1]);
    let p = if less(&a, &b) { if less(&b, &c) { b } else if less(&a, &c) { c } else { a } } else if less(&a, &c) { a } else if less(&b, &c) { c } else { b };
    let (mut i, mut j) = (0, v.len() - 1);
    loop {
        while less(&v[i], &p) { i += 1; }
        while less(&p, &v[j]) { j -= 1; }
        if i >= j { break; }
        v.swap(i, j);
        i += 1; j -= 1;
    }
    quick(&mut v[..i], less);
    quick(&mut v[i..], less);
}
fn heap<T: Copy, F: Fn(&T, &T) -> bool>(v: &mut [T], less: F) {
    fn down<T: Copy, F: Fn(&T, &T) -> bool>(v: &mut [T], mut i: usize, n: usize, less: &F) {
        loop {
            let mut c = 2 * i + 1;
            if c >= n { return; }
            if c + 1 < n && less(&v[c], &v[c + 1]) { c += 1; }
            if !less(&v[i], &v[c]) { return; }
            v.swap(i, c);
            i = c;
        }
    }
    let n = v.len();
    for i in (0..n / 2).rev() { down(v, i, n, &less); }
    for i in (1..n).rev() { v.swap(0, i); down(v, 0, i, &less); }
}
#[derive(Clone, Copy)]
struct Rec { key: u32, weight: f32, id: u32 }
fn main() {
    let n = size();
    let mut r = Rng { s: 987654321 };
    let a = slice(n, 0u64);
    for x in a.iter_mut() { *x = r.next() % 1000000; }
    quick(a, &|x, y| x < y);
    let b = slice(n, Rec { key: 0, weight: 0.0, id: 0 });
    for (i, x) in b.iter_mut().enumerate() { *x = Rec { key: (r.next() % 5000) as u32, weight: r.float() as f32, id: i as u32 }; }
    quick(b, &|x, y| x.key < y.key || x.key == y.key && x.weight < y.weight);
    let c = slice(n / 4, 0i32);
    for x in c.iter_mut() { *x = r.next() as i32; }
    heap(c, |x, y| x > y);
    let mut sum = 0u64;
    for i in 0..n { sum = sum.wrapping_mul(31).wrapping_add(a[i] ^ b[i].id as u64); }
    for x in c.iter() { sum = sum.wrapping_mul(31).wrapping_add(*x as u32 as u64); }
    for _ in 0..n {
        let k = r.next() % 1000000;
        let (mut lo, mut hi) = (0, n);
        while lo < hi { let m = (lo + hi) / 2; if a[m] < k { lo = m + 1; } else { hi = m; } }
        sum += lo as u64;
    }
    show(sum);
}
