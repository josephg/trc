// SPEC 11.4. Many arguments and many captures, of all widths, so that some are passed on the stack.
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

fn call<F>(f: F) -> i64
where
    F: Fn(i64, u8, i16, u32, bool, char, i64, usize, i8, u16, i32, i64) -> i64,
{
    f(1, 255, -2, 4000000000, true, 'x', -7, 8, -9, 65535, -11, 12)
}
fn plain(a: i64, b: u8, c: i16, d: u32, e: bool, f: char, g: i64, h: usize, i: i8, j: u16, k: i32, l: i64) -> i64 {
    a + b as i64 + c as i64 + d as i64 + e as i64 + f as i64 + g + h as i64 + i as i64 + j as i64 + k as i64 + l
}
fn slices<F: FnMut(&[u8], &str, (i64, i64), [u8; 3], &mut i64, &[u8], &str, i64) -> usize>(mut f: F) -> usize {
    let mut n = 1;
    f(b"ab", "cde", (4, 5), [6, 7, 8], &mut n, b"9", "ten", 11) + n as usize
}
fn once<R, F: FnOnce() -> R>(f: F) -> R {
    f()
}
type Ten = fn(i64, i64, i64, i64, i64, i64, i64, i64, i64, i64) -> i64;
fn main() {
    p(call(plain));
    let q = 1000000;
    p(call(|a, b, c, d, e, f, g, h, i, j, k, l| {
        let x = a * b as i64 - c as i64 + d as i64;
        let y = if e { f as i64 } else { g };
        (x + y) * 2 + h as i64 * i as i64 + j as i64 - k as i64 + l * q
    }));
    p(call(|_, _, _, _, _, _, _, _, _, _, _, l| l));
    let ten: Ten = |a, b, c, d, e, f, g, h, i, j| a - b + c - d + e - f + g - h + i * 100 - j * 1000;
    p(ten(1, 2, 3, 4, 5, 6, 7, 8, 9, 10));
    nl();
    let mut t = 0;
    let r = slices(|a, b, c, d, e, f, g, h| {
        t += a.len() * 100 + b.len() * 10 + f.len();
        *e = c.0 * c.1 + d[2] as i64 + h;
        g.len()
    });
    p(r as i64);
    p(t as i64);
    nl();
    let (a, b, c, d) = (1u8, -2i16, 3u32, -4i64);
    let (e, f, g, h) = (true, 'y', 5usize, -6i8);
    let (i, j, k, l) = ([7u8; 3], "eight", (9u8, 10i64), -11i32);
    let mut m = 12u16;
    let sum = || {
        a as i64
            + b as i64
            + c as i64
            + d
            + e as i64
            + f as i64
            + g as i64
            + h as i64
            + i[2] as i64
            + j.len() as i64
            + k.0 as i64
            + k.1
            + l as i64
    };
    p(sum());
    p(once(sum));
    let mut f2 = |x: i64| {
        m += a as u16;
        x * m as i64 + g as i64 + k.1
    };
    f2(0);
    p(f2(2));
    let own = move || {
        a as i64 * 2
            + b as i64 * 3
            + c as i64 * 5
            + d * 7
            + e as i64 * 11
            + f as i64 * 13
            + g as i64 * 17
            + h as i64 * 19
            + i[0] as i64 * 23
            + j.len() as i64 * 29
            + k.1 * 31
            + l as i64 * 37
            + m as i64 * 41
    };
    m = 0;
    p(own());
    p(m as i64);
    nl();
}
