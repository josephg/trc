// `unimplemented!` with a message, in a trait's provided method.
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

fn hide(n: i64) -> i64 {
    n
}
trait T {
    fn known(&self) -> i64;
    fn unknown(&self) -> i64 {
        p(2);
        unimplemented!("unknown")
    }
}
impl T for i64 {
    fn known(&self) -> i64 {
        *self
    }
}
fn main() {
    p(hide(3).known());
    p(hide(3).unknown());
    p(4);
}
