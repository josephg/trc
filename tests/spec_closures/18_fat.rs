// SPEC 11.4. Slices and strings as captures, parameters and results; coercions at calls of closures.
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

struct Text<'a> {
    s: &'a str,
    cut: &'a [u8],
}
fn puts(s: &str) {
    let b = s.as_bytes();
    for i in 0..b.len() {
        put(b[i]);
    }
    put(b' ');
}
fn split<F: Fn(u8) -> bool, G: FnMut(&[u8])>(b: &[u8], f: F, mut g: G) {
    let mut from = 0;
    for i in 0..b.len() {
        if f(b[i]) {
            g(&b[from..i]);
            from = i + 1;
        }
    }
    g(&b[from..]);
}
fn with<R, F: FnOnce(&mut [i64], &str) -> R>(f: F) -> R {
    let mut a = [1, 2, 3, 4];
    f(&mut a, "four")
}
fn bytes<F: Fn() -> &'static [u8]>(f: F) -> i64 {
    let b = f();
    b.len() as i64 * 1000 + b[0] as i64
}
fn size<T>(_: &T) -> i64 {
    core::mem::size_of::<T>() as i64
}
fn sum(v: &[i64]) -> i64 {
    let mut t = 0;
    for i in 0..v.len() {
        t += v[i];
    }
    t
}
fn main() {
    let name = "name";
    let f = || puts(name);
    f();
    let f = move |s: &str| {
        puts(s);
        puts(name);
        s.len() + name.len()
    };
    p(f("other") as i64);
    p(size(&f));
    let sep = b", ";
    split(b"ab, c,def", |c| c == sep[0], |w| p(w.len() as i64));
    let line = b"a bcd ef";
    split(line, |c| c == sep[1], |w| p(w.len() as i64));
    let mut best = 0;
    split(
        line,
        |c| c == b' ',
        |w| {
            if w.len() > best {
                best = w.len();
            }
        },
    );
    let longest = &line[..best];
    p(longest.len() as i64);
    nl();
    p(with(|v, s| {
        v[0] = s.len() as i64;
        sum(&v[..2]) * 100 + sum(v)
    }));
    let mut a = [5i64, 6, 7];
    let k = 2;
    let tail = |v: &[i64]| sum(&v[k..]);
    // Arrays behind references become slices at the call of a closure with a known type.
    p(tail(&a));
    let mut set = |i: usize| {
        let m: &mut [i64] = &mut a[1..];
        m[i] = 0;
        m.len()
    };
    p(set(1) as i64);
    p(sum(&a));
    let v = &a[..];
    let g = || v[0] + v.len() as i64;
    p(g());
    let r = &mut a[..2];
    let mut h = |x| {
        r[0] = x;
        r[1] += x;
    };
    h(1);
    h(2);
    p(sum(&a));
    nl();
    p(bytes(|| b"xyz"));
    p(bytes(|| "hello".as_bytes()));
    p(bytes(|| &b"hello"[1..3]));
    let t = Text {
        s: "text",
        cut: &b"cutting"[3..],
    };
    let f = |u: Text| u.cut.len() * 10 + u.s.len();
    let g = || (t.s, t.cut);
    p(g().0.len() as i64 * 10 + g().1[0] as i64);
    p(f(t) as i64);
    let pick = |b: bool| if b { "yes" } else { "no" };
    puts(pick(true));
    puts(pick(false));
    nl();
}
