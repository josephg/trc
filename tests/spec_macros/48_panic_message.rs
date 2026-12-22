// `panic!` without and with a message, in the arms of a `match` in a macro.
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
enum Opt {
    None,
    Some(i64),
}
fn get(n: i64) -> Opt {
    if n > 0 { Opt::Some(n * 2) } else { Opt::None }
}
macro_rules! expect {
    ($e:expr) => {
        match $e {
            Opt::Some(x) => x,
            Opt::None => panic!(),
        }
    };
    ($e:expr, $m:literal) => {
        match $e {
            Opt::Some(x) => x,
            Opt::None => panic!($m),
        }
    };
}
fn main() {
    p(expect!(get(hide(1))));
    p(expect!(get(hide(2)), "no value"));
    p(expect!(get(hide(-1)), "no value"));
    p(9);
}
