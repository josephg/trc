// What closures capture, and how.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn num(n: u64) {
    if n >= 10 {
        num(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn p(n: i64) {
    if n < 0 {
        put(b'-');
        num((n as u64).wrapping_neg());
    } else {
        num(n as u64);
    }
    put(b' ');
}
fn nl() {
    put(b'\n');
}
#[derive(Clone, Copy)]
struct P {
    x: i32,
    y: i64,
}
struct Big {
    a: [i64; 6],
    n: P,
    s: &'static str,
}
struct Token(i32);
fn main() {
    // Shared.
    let a = 5;
    let f = || a + 1;
    p((f() + a) as i64);
    // Unique; the variable is seen changed afterwards.
    let mut n = 0i64;
    let mut inc = |d: i64| {
        n += d;
        n
    };
    p(inc(3));
    p(inc(4));
    p(n);
    // A copy: later changes are not seen, and changes inside stay inside.
    let mut c = 10;
    let mut g = move || {
        c += 1;
        c
    };
    p(g());
    p(g());
    p(c);
    c = 50;
    p(g());
    p(c);
    nl();
    // Moved.
    let t = Token(7);
    let h = || {
        let u = t;
        u.0
    };
    p(h() as i64);
    let t = Token(8);
    let h = move || t.0;
    p(h() as i64);
    p(h() as i64);
    // Aggregates, by reference and by value, whole and in part.
    let mut b = Big { a: [1, 2, 3, 4, 5, 6], n: P { x: 1, y: 2 }, s: "hey" };
    let sum = |k: usize| b.a[k] + b.n.y + b.s.len() as i64;
    p(sum(2));
    p(sum(5));
    {
        let mut w = || {
            b.n.x += 1;
            b.a[1] = 100;
        };
        w();
        w();
    }
    p(b.n.x as i64);
    p(b.a[1]);
    let mv = move || b.a[1] + b.n.x as i64;
    b.n.x = 77;
    b.a[1] = 0;
    p(mv());
    p(b.n.x as i64);
    nl();
    // Different fields at once.
    let mut q = P { x: 1, y: 2 };
    {
        let mut fx = || q.x += 10;
        let r = &q.y;
        fx();
        p(*r);
    }
    p(q.x as i64);
    // Through references.
    let mut v = [1, 2, 3];
    {
        let r = &mut v;
        let mut set = |i: usize, x: i32| r[i] = x;
        set(0, 9);
        set(2, 8);
        r[1] = 7;
    }
    p(v[0] as i64 * 100 + v[1] as i64 * 10 + v[2] as i64);
    let s: &[i32] = &v[1..];
    let l = || s.len() + s[0] as usize;
    p(l() as i64);
    let m = move || s.len() + s[1] as usize;
    p(m() as i64);
    let st = "text";
    let l = move || st.len();
    p(l() as i64);
    nl();
    // Unit, never written; empty bodies.
    let u = ();
    let e = || u;
    e();
    let z = || {};
    z();
    (|| ())();
    p((|x: i64| x + 1)(4));
    let nested = |x: i64| move |y: i64| x * 10 + y;
    p(nested(3)(4));
    let k = nested(5);
    p(k(6));
    p(k(7));
    nl();
}
