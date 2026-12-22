// SPEC 11.5. Parameters drop after all other locals, in reverse; `_` in a parameter keeps the argument to the end.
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
fn two(_a: D, _b: D) {
    let _c = D(3);
    put(b'.');
}
fn ignored(_: D, _b: D, _: D) {
    let _c = D(9);
    put(b'.');
}
fn moved(a: D, b: D) -> D {
    let _c = D(9);
    p(b.0);
    a
}
fn pair((a, b): (D, D), _c: D) -> i64 {
    a.0 + b.0
}
fn half((_, b): (D, D), _c: D) -> i64 {
    put(b'h');
    b.0
}
fn fields(S { b, .. }: S) -> i64 {
    put(b'f');
    b.0
}
fn mutable(mut a: D, _b: D) {
    a = D(a.0 + 100);
    put(b'm');
}
fn shadow(a: D) {
    let a = D(a.0 + 50);
    p(a.0);
}
impl S {
    fn new(n: i64) -> S {
        S { b: D(n), a: D(n + 1) }
    }
    fn eat(self, _other: D) -> i64 {
        let _l = D(70);
        self.a.0
    }
    fn take_b(self) -> D {
        self.b
    }
    fn keep(&self, _other: D) -> i64 {
        self.b.0
    }
}
fn main() {
    two(D(1), D(2));
    nl();
    ignored(D(1), D(2), D(3));
    nl();
    let r = moved(D(1), D(2));
    put(b'r');
    p(r.0);
    nl();
    p(pair((D(1), D(2)), D(3)));
    nl();
    p(half((D(1), D(2)), D(3)));
    nl();
    p(fields(S { a: D(1), b: D(2) }));
    nl();
    mutable(D(1), D(2));
    nl();
    shadow(D(1));
    nl();
    p(S::new(10).eat(D(12)));
    nl();
    let b = S::new(20).take_b();
    put(b'b');
    let s = S::new(30);
    p(s.keep(D(32)));
    p(b.0);
    nl();
}
