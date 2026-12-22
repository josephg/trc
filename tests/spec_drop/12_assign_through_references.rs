// SPEC 11.5. `*p = v` always drops the old value.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn digits(n: u64) {
    if n >= 10 {
        digits(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
// Prints `n` and a space.
fn p(n: i64) {
    if n < 0 {
        put(b'-');
        digits((n as u64).wrapping_neg());
    } else {
        digits(n as u64);
    }
    put(b' ');
}
fn nl() {
    put(b'\n');
}
// Prints its number when it is dropped.
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {
        put(b'~');
        p(self.0);
    }
}

struct S {
    a: D,
    b: D,
}
enum M {
    No,
    Yes(D),
}
struct V<'a> {
    r: &'a mut S,
}
fn set(d: &mut D, n: i64) {
    *d = D(n);
    put(b',');
}
fn give(d: &mut D, e: D) {
    *d = e;
    put(b',');
}
fn at(a: &mut [D], i: usize, n: i64) {
    a[i] = D(n);
}
fn put_in(m: &mut M, d: D) {
    if let M::Yes(old) = m {
        p(old.0);
        *old = d;
    } else {
        *m = M::Yes(d);
    }
}
fn clear(m: &mut M) {
    *m = M::No;
    put(b'c');
}
impl S {
    fn reset(&mut self, n: i64) {
        self.a = D(n);
        self.b = D(n + 1);
    }
    fn whole(&mut self, n: i64) {
        *self = S { b: D(n), a: D(n + 1) };
    }
}
fn pick<'a>(c: bool, a: &'a mut D, b: &'a mut D) -> &'a mut D {
    put(b'k');
    if c {
        a
    } else {
        b
    }
}
fn swap(a: &mut D, b: &mut D) {
    unsafe {
        let p: *mut D = a;
        let q: *mut D = b;
        let t = p.read();
        p.write(q.read());
        q.write(t);
    }
}
fn main() {
    let mut d = D(1);
    set(&mut d, 2);
    give(&mut d, D(3));
    p(d.0);
    nl();
    let mut s = S { a: D(10), b: D(11) };
    set(&mut s.b, 12);
    s.reset(20);
    put(b'.');
    s.whole(30);
    put(b'.');
    let v = V { r: &mut s };
    v.r.a = D(40);
    *v.r = S { a: D(41), b: D(42) };
    put(b'.');
    nl();
    let mut a = [D(50), D(51), D(52)];
    at(&mut a, 1, 53);
    at(&mut a[1..], 1, 54);
    set(&mut a[0], 55);
    nl();
    let mut m = M::No;
    clear(&mut m);
    put_in(&mut m, D(60));
    put_in(&mut m, D(61));
    clear(&mut m);
    clear(&mut m);
    put_in(&mut m, D(62));
    nl();
    // The value first, then the place.
    *pick(false, &mut d, &mut s.a) = add(70);
    let r = &mut d;
    *r = D(71);
    let rr = &mut *r;
    *rr = D(72);
    nl();
    swap(&mut d, &mut s.b);
    p(d.0);
    p(s.b.0);
    nl();
}
fn add(n: i64) -> D {
    p(n);
    D(n + 1)
}
