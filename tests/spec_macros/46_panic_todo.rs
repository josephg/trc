// `todo!` as the body of fns with any result.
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
fn never_written() -> [u8; 3] {
    todo!("later")
}
fn later(n: i64) -> (&'static str, i64) {
    if n < 0 {
        let _a = never_written();
    }
    p(n);
    todo!()
}
fn main() {
    p(hide(1));
    let q = later(hide(5));
    p(q.0.len() as i64);
}
