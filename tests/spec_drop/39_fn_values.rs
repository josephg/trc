// SPEC 11.4 and 11.5. Owned values through fn pointers, fn items and constructors.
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

struct W(D);
enum E {
    V(D, D),
}
fn pass(d: D) -> D {
    put(b'>');
    d
}
fn drop_it(_d: D) -> D {
    D(0)
}
fn take(d: D) {
    put(b't');
    p(d.0);
}
fn call<A, R, F: Fn(A) -> R>(f: F, a: A) -> R {
    f(a)
}
fn make(n: i64) -> D {
    D(n)
}
struct Table {
    fs: [fn(D) -> D; 2],
    d: D,
}
impl Table {
    fn run(self, i: usize) -> D {
        (self.fs[i])(self.d)
    }
    fn new(n: i64) -> Table {
        Table { fs: [pass, drop_it], d: D(n) }
    }
}
fn main() {
    let f: fn(D) -> D = pass;
    let d = f(f(D(1)));
    put(b'.');
    p(d.0);
    nl();
    call(take, D(2));
    let w = call(W, D(3));
    p(w.0 .0);
    let e: fn(D, D) -> E = E::V;
    let E::V(a, _) = e(D(4), D(5));
    put(b'.');
    p(a.0);
    p(call(make, 6).0);
    nl();
    let r = Table::new(7).run(0);
    p(r.0);
    let r = Table::new(8).run(1);
    p(r.0);
    let g = if r.0 == 0 { pass } else { drop_it };
    g(r);
    put(b'.');
    call(|d| call(|e: D| p(e.0), d), D(9));
    nl();
}
