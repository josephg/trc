// `assert!` that fails: output so far, then exit status 101, no destructors.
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

fn hide(n: i64) -> i64 {
    n
}
fn main() {
    let d = D(1);
    assert!(d.0 == 1, "holds");
    p(1);
    let bad = hide(d.0) + 1;
    let _e = D(2);
    assert!(D(3).0 == bad, "does not hold");
    p(2);
}
