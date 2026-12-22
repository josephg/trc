// SPEC 11.5 and 8.3. A panic inside `drop`: the other fields and values do not drop.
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

struct Bad {
    d: D,
    n: i64,
}
impl Drop for Bad {
    fn drop(&mut self) {
        put(b'B');
        p(100 / self.n);
    }
}
fn main() {
    let _a = D(1);
    {
        let _ok = Bad { d: D(2), n: 5 };
    }
    nl();
    let _t = (D(3), Bad { d: D(4), n: 0 }, D(5));
    let _b = D(6);
    put(b'.');
}
