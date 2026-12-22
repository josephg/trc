// Which places are captured, seen through the size of closures and in what is Copy.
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
struct Tok(i64);
struct S {
    a: i64,
    b: Tok,
    c: [i64; 4],
    t: (u8, i64),
}
#[derive(Clone, Copy)]
struct D {
    x: i64,
    y: i64,
}
enum E {
    One(i64, Tok),
    Two,
}
struct Pair<T> {
    l: T,
    r: T,
    n: i64,
}
fn size<F>(_: &F) {
    p(core::mem::size_of::<F>() as i64);
}
fn copy<F: Copy>(f: F) -> F {
    f
}
fn eat(t: Tok) -> i64 {
    t.0
}
fn fresh() -> S {
    S { a: 1, b: Tok(2), c: [3, 4, 5, 6], t: (7, 8) }
}
fn generic<T: Copy>(q: &Pair<T>, mut o: Pair<T>, w: Pair<T>) -> T {
    let f = || (q.l, q.r, q.n);
    size(&f);
    let g = || (o.l, o.n);
    size(&g);
    let h = move || o.n + w.n;
    size(&h);
    copy(h)();
    let r = &mut o;
    let mut k = || {
        r.l = w.r;
        r.n += 1;
    };
    size(&k);
    k();
    p(o.n);
    let v = move || (o.l, w.l).0;
    size(&v);
    v();
    f().0
}
fn main() {
    let mut s = fresh();
    // By reference, each place on its own.
    size(&|| s.a);
    size(&|| s.a + s.t.1);
    size(&|| s.a + s.t.1 + s.b.0);
    size(&|| {
        let q = &s;
        q.a + s.t.1
    });
    size(&|| s.c[0] + s.c[1]);
    size(&|| {
        s.a = 5;
        s.t.0 = 1;
    });
    nl();
    // Values.
    let f = copy(move || s.a);
    size(&f);
    p(f() + f());
    let f = copy(move || s.b.0 + s.a);
    size(&f);
    p(f());
    let f = move || s.c[1] + s.c[2] + s.t.1;
    size(&f);
    p(f());
    let f = || {
        let t = s.b;
        t.0 + s.a
    };
    size(&f);
    p(f());
    p(s.a);
    let s = fresh();
    let f = move || {
        let q = &s;
        q.a
    };
    size(&f);
    p(f());
    nl();
    // Behind references.
    let s = fresh();
    let r = &s;
    let f = copy(|| r.a + r.t.1 + r.c[2]);
    size(&f);
    p(f());
    let f = copy(move || r.a + r.t.1);
    size(&f);
    p(f());
    let mut s = fresh();
    let m = &mut s;
    let f = || m.a + m.t.1;
    size(&f);
    p(f());
    let mut f = || {
        m.a += 1;
        m.t.1 += m.c[1];
    };
    size(&f);
    f();
    f();
    let f = move || m.a + m.t.1;
    size(&f);
    p(f());
    let mut d = D { x: 1, y: 2 };
    let m = &mut d;
    let mut f = || {
        m.x += 10;
        *m
    };
    size(&f);
    p(f().x + f().y);
    let rr = &&mut *m;
    let f = || rr.x + rr.y;
    size(&f);
    p(f());
    nl();
    // Slices and strings.
    let v = [1i64, 2, 3];
    let w = &v[..];
    let f = || w[0] + w.len() as i64;
    size(&f);
    p(f());
    let t = ("abc", 1);
    let f = move || t.0.len();
    size(&f);
    p(f() as i64);
    let mut v2 = [1i64, 2, 3];
    let w = &mut v2[1..];
    let mut f = |i: usize| {
        w[i] += 1;
        w.len()
    };
    size(&f);
    f(1);
    f(1);
    p(v2[2]);
    nl();
    // Patterns.
    let s = fresh();
    let f = || {
        let S { a, t: (_, z), .. } = s;
        a + z
    };
    size(&f);
    p(f());
    let f = move || {
        let S { a, ref c, .. } = s;
        a + c[3]
    };
    size(&f);
    p(f());
    let e = E::One(4, Tok(5));
    let f = || match e {
        E::One(x, _) => x,
        E::Two => 0,
    };
    size(&f);
    p(f() + f());
    let f = || match e {
        E::One(x, t) => x + eat(t),
        E::Two => 0,
    };
    size(&f);
    p(f());
    let s = fresh();
    let f = move || {
        let _ = s;
        let _ = s.b;
        3
    };
    size(&f);
    p(f() + eat(s.b));
    nl();
    p(generic(&Pair { l: 1i64, r: 2, n: 3 }, Pair { l: 4, r: 5, n: 6 }, Pair { l: 7, r: 8, n: 9 }));
    p(generic(&Pair { l: 1u8, r: 2, n: 3 }, Pair { l: 4, r: 5, n: 6 }, Pair { l: 7, r: 8, n: 9 }) as i64);
    p(generic(&Pair { l: "a", r: "b", n: 3 }, Pair { l: "c", r: "d", n: 6 }, Pair { l: "e", r: "f", n: 9 }).len() as i64);
    nl();
    // Closures in closures.
    let mut s = fresh();
    let mut f = || {
        let mut g = || {
            s.a += 1;
            s.t.1 += 1;
        };
        size(&g);
        g();
        g();
    };
    size(&f);
    f();
    p(s.a + s.t.1);
    let f = || {
        let g = move || s.a + s.c[0];
        size(&g);
        g()
    };
    size(&f);
    p(f());
    let f = move || {
        let g = || s.a + s.b.0;
        size(&g);
        g()
    };
    size(&f);
    p(f());
    let (a, b, c) = (1u8, 2i64, 3u16);
    size(&move || a as i64 + b + c as i64);
    nl();
}
