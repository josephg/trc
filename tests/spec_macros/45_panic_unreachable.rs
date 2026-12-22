// `unreachable!` as an operand of any type.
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
fn pick(x: i64) -> i64 {
    match x {
        1 => 10,
        2 => 20,
        _ => unreachable!("only 1 and 2"),
    }
}
fn main() {
    p(pick(hide(1)));
    p(pick(hide(2)));
    let x: &str = if hide(3) == 3 { unreachable!() } else { "a" };
    p(x.len() as i64);
}
