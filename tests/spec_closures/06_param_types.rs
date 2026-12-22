// SPEC 11.4. Parameter types come from the expected bound, from annotations, or from what follows.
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
struct P {
    x: i64,
    y: i64,
}
impl P {
    fn sum(&self) -> i64 {
        self.x + self.y
    }
}
enum Opt<T> {
    None,
    Some(T),
}
fn on_p<R, F: Fn(P) -> R>(f: F) -> R {
    f(P { x: 2, y: 3 })
}
fn on_ref<F>(v: &[P], f: F) -> i64
where
    F: Fn(&P, usize) -> i64,
{
    let mut t = 0;
    for i in 0..v.len() {
        t += f(&v[i], i);
    }
    t
}
fn on_mut<F: FnMut(&mut P)>(p: &mut P, mut f: F) {
    f(p);
    f(p);
}
// The bound is about a type parameter that an earlier argument fixes.
fn on_t<T, U, F: Fn(T) -> U>(t: T, f: F) -> U {
    f(t)
}
fn fold<T: Copy, A, F: FnMut(A, T) -> A>(v: &[T], a: A, mut f: F) -> A {
    let mut a = a;
    for i in 0..v.len() {
        a = f(a, v[i]);
    }
    a
}
fn main() {
    // From the bound: fields and methods are known at once.
    p(on_p(|q| q.x * 10 + q.y));
    p(on_p(|q| q.sum()));
    p(on_p(|q| P { x: q.y, y: q.x }).x);
    p(on_ref(&[P { x: 1, y: 2 }, P { x: 3, y: 4 }], |q, i| {
        q.sum() * (i as i64 + 1)
    }));
    let mut q = P { x: 1, y: 1 };
    on_mut(&mut q, |r| {
        r.x += 2;
        r.y *= 3;
    });
    p(q.sum());
    p(on_t(P { x: 6, y: 7 }, |q| q.y));
    p(on_t(b"abc", |s| s.len()) as i64);
    p(fold(&[1u8, 2, 3], 0i64, |a, b| a * 10 + b as i64));
    p(fold(&[P { x: 1, y: 2 }], 5, |a, b| a + b.x) as i64);
    nl();
    // From annotations.
    let f = |q: &P| q.sum();
    p(f(&q));
    let f = |a: u8, b: &mut [i64], c: (i64, bool)| -> i64 {
        b[0] += 1;
        a as i64 + b[0] + c.0 + c.1 as i64
    };
    let mut v = [1, 2];
    p(f(3, &mut v, (4, true)));
    p(v[0]);
    // From later use.
    let add = |a, b| a + b * 2;
    p(add(3i64, 4i64));
    let id = |a| a;
    p(id(P { x: 8, y: 9 }).y);
    let same = |a, b: i64| if a { b } else { -b };
    p(same(false, 1));
    let wide = |a| a;
    let r: u64 = wide(1 << 40);
    p(r as i64);
    let fall = |a| a + 1;
    p(fall(2) as i64);
    nl();
    // A result type that is annotated, with a tail that needs it.
    let mk = |b: bool| -> Opt<u8> {
        if b {
            Opt::Some(200)
        } else {
            Opt::None
        }
    };
    p(match mk(true) {
        Opt::Some(x) => x as i64,
        Opt::None => 0,
    });
    p(match mk(false) {
        Opt::Some(x) => x as i64,
        Opt::None => 0,
    });
    let sl = |v: &'static [u8; 3]| -> &'static [u8] { v };
    p(sl(b"xyz").len() as i64);
    let _unit = |_: i64, _: P| {};
    _unit(1, q);
    p(on_t(1, |_| 4));
    nl();
}
