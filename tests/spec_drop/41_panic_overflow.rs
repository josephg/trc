// SPEC 11.5 and 8.3. A panic runs no destructors, whatever is alive.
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

impl D {
    fn val(&self) -> i64 {
        self.0
    }
}
fn hide(n: i64) -> i64 {
    n
}
fn deep(n: i64, d: D) -> i64 {
    let _l = D(n);
    let f = move || d.val();
    if n == 0 {
        let t = (D(50), [D(51), D(52)]);
        return t.1[0].0 + (hide(i64::MAX) + f());
    }
    deep(n - 1, D(n * 10)) + 1
}
fn main() {
    let _a = D(1);
    {
        let _b = D(2);
    }
    p(deep(hide(2), D(3)));
}
