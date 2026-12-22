// `assert_eq!` that fails inside a macro in a fn with values to drop.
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
macro_rules! equal {
    ($a:expr, $b:expr) => {{
        let _g = D(5);
        assert_eq!($a, $b);
    }};
}
fn main() {
    let _d = D(1);
    equal!(hide(1), 1);
    p(1);
    equal!({ p(2); hide(2) }, { p(3); 3 });
    p(4);
}
