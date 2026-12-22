// SPEC 11.5 and 8.3. A panic in the middle of building a value, after some things have dropped.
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
fn hide(n: usize) -> usize {
    n
}
fn make(n: i64) -> D {
    p(n);
    D(n)
}
fn eat(_d: D) {}
fn main() {
    let list = [D(1), D(2)];
    for i in 0..3 {
        let _g = D(10 + i as i64);
        let s = S { a: make(20), b: D(make(list[hide(i)].0).0 + 5) };
        eat(s.a);
        put(b'.');
        p(s.b.0);
        nl();
    }
}
