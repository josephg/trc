// SPEC 11.4. Edition 2021 captures places, not variables. All captures here are references or i64, so that the
// sizes printed do not depend on layout decisions.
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

struct In {
    x: i64,
    y: i64,
}
struct S {
    a: i64,
    b: i64,
    c: In,
}
struct Nc([i64; 2]);
struct Nc2(i64, Nc);
struct Two {
    l: Nc,
    r: Nc,
}
fn size<T>(_: &T) -> i64 {
    core::mem::size_of::<T>() as i64
}
fn eat(n: Nc) -> i64 {
    n.0[0] + n.0[1]
}
fn twice<F: Fn() -> i64 + Copy>(f: F) -> i64 {
    let g = f;
    g() * 10 + f()
}
fn behind(s: &S, m: &mut S) {
    // Behind a shared reference one reborrow is enough; behind a unique one, one for each place.
    let f = || s.a + s.b + s.c.x;
    p(size(&f));
    p(f());
    let g = move || s.a + s.b + s.c.x;
    p(size(&g));
    p(g());
    let mut h = || {
        m.a += 1;
        m.c.y += 1;
    };
    p(size(&h));
    h();
    let mut k = move || {
        m.a += 1;
        m.c.y += 1;
        m.a * m.c.y
    };
    p(size(&k));
    p(k());
}
fn main() {
    let mut s = S {
        a: 1,
        b: 2,
        c: In { x: 3, y: 4 },
    };
    // The other fields stay usable while the closure lives.
    let mut f = || s.a += 10;
    s.b += 1;
    f();
    s.c.x += 1;
    f();
    p(s.a);
    p(s.b);
    p(s.c.x);
    let ra = &mut s.a;
    let f = || s.b + s.c.y;
    *ra += 1;
    p(f());
    p(size(&f));
    p(s.a);
    nl();
    // A place and a part of it: one capture of the larger place.
    let f = || (&s.c).x + s.c.y;
    p(size(&f));
    let f = || s.a + s.b + s.c.x + s.c.y;
    p(size(&f));
    p(f());
    let f = move || s.a + s.c.y;
    p(size(&f));
    s.a = 0;
    p(f());
    let f = || s.c.x;
    p(size(&f));
    // Nothing is used: nothing is captured.
    let f = || {
        let _ = s;
    };
    f();
    p(size(&f));
    let f = move || 5i64;
    p(size(&f) + f());
    nl();
    behind(
        &S {
            a: 1,
            b: 2,
            c: In { x: 3, y: 4 },
        },
        &mut s,
    );
    p(s.a);
    p(s.c.y);
    nl();
    // One field is moved, the other one borrowed; then the borrowed one is still there.
    let t = Two {
        l: Nc([1, 2]),
        r: Nc([3, 4]),
    };
    let f = || eat(t.l) + t.r.0[1];
    p(size(&f));
    p(f());
    p(t.r.0[0]);
    // Elements of arrays are not places of their own.
    let mut a = [(1i64, 2i64), (3, 4)];
    let mut f = |i: usize| {
        a[i].0 += 5;
        a[1].1
    };
    p(size(&f));
    p(f(1));
    p(a[1].0);
    // Fields of tuples are.
    let mut t = (1i64, (2i64, 3i64));
    let mut f = || (t.1).0 += 1;
    t.0 += 1;
    (t.1).1 += t.0;
    f();
    p(t.0 * 100 + (t.1).0 * 10 + (t.1).1);
    // Only the i64 is captured, so the closure is Copy, although the variable is not.
    let n = Nc2(6, Nc([7, 8]));
    let f = move || n.0;
    p(size(&f));
    p(twice(f));
    p(eat(n.1));
    nl();
}
