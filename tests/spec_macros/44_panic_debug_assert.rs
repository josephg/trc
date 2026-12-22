// `debug_assert_eq!` that fails: they are on, as with rustc -C debug-assertions=on.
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
fn main() {
    debug_assert!(hide(1) == 1);
    debug_assert_ne!(hide(1), 2);
    p(cfg!(debug_assertions) as i64);
    debug_assert_eq!(hide(b'a' as i64), 98, "byte");
    p(2);
}
