// SPEC 11.4. Structs, enums, tuples and arrays as captures, parameters and results of closures.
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

#[derive(Clone, Copy)]
struct Small {
    a: u8,
    b: i16,
}
#[derive(Clone, Copy)]
struct Big {
    v: [i64; 5],
    s: Small,
}
#[derive(Clone, Copy)]
enum E {
    Unit,
    One(Big),
    Two { x: Small, y: u32 },
}
fn make<R, F: Fn(i64) -> R>(f: F) -> R {
    f(2)
}
fn pass<A, R, F: FnOnce(A, Small, A) -> R>(a: A, b: A, f: F) -> R {
    f(a, Small { a: 250, b: -300 }, b)
}
fn sum(b: &Big) -> i64 {
    let mut t = b.s.a as i64 + b.s.b as i64;
    for i in 0..b.v.len() {
        t += b.v[i];
    }
    t
}
fn val(e: &E) -> i64 {
    match e {
        E::Unit => 0,
        E::One(b) => sum(b),
        E::Two { x, y } => x.a as i64 * x.b as i64 + *y as i64,
    }
}
fn main() {
    let s = Small { a: 7, b: -8 };
    let b = Big { v: [1, 2, 3, 4, 5], s };
    // Results in memory and in registers, built from captures.
    let r = make(|k| Big { v: [k; 5], ..b });
    p(sum(&r));
    let r = make(move |k| Big {
        s: Small { a: k as u8, ..s },
        ..b
    });
    p(sum(&r));
    p(make(|k| Small { a: 1, b: k as i16 }).b as i64);
    p(make(|k| (k, s, k as u8)).1.a as i64);
    p(make(|k| [s, Small { a: 9, b: k as i16 }])[1].a as i64);
    p(val(&make(|_| E::One(b))));
    p(val(&make(|k| E::Two { x: s, y: k as u32 })));
    p(val(&make(|_| E::Unit)));
    nl();
    p(pass(b, r, |x, y, z| sum(&x) * 1000 + y.a as i64 + y.b as i64 + sum(&z)));
    p(pass(E::One(b), E::Unit, |x, y, z| {
        val(&x) + val(&z) * 1000 + y.b as i64
    }));
    p(pass([1i64, 2, 3], [4, 5, 6], |x, _, z| x[0] * z[2]));
    p(pass((), (), |_, y, _| y.a as i64));
    p(pass('y', 'x', |c, _, d| c as i64 - d as i64));
    nl();
    // Mutated as a whole and in parts.
    let mut m = b;
    let mut f = |i: usize, e: E| {
        m.v[i] += val(&e);
        m.s.a -= 1;
        let old = m;
        m = Big { v: [m.v[i]; 5], s: m.s };
        old
    };
    let o1 = f(0, E::Two { x: s, y: 100 });
    let o2 = f(1, E::One(b));
    p(sum(&o1));
    p(sum(&o2));
    p(sum(&m));
    // The closure's own copy, changed on each call; the result is a copy of that.
    let mut own = move || {
        m.v[4] += 1;
        m
    };
    let q = own();
    let q2 = own();
    p(q2.v[4] - q.v[4]);
    p(q2.v[4] - m.v[4]);
    let nest = |a: [[u8; 3]; 2], i: usize, j: usize| a[i][j];
    p(nest([[1, 2, 3], [4, 5, 6]], 1, 2) as i64);
    nl();
}
