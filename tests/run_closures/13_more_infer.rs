// Expected types that reach closures by other ways.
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
struct Btn<F: Fn(i64) -> i64> {
    cb: F,
    alt: fn(&Pt) -> i64,
}
struct Pt {
    x: i64,
    y: i64,
}
#[derive(Clone, Copy)]
enum Act {
    Go(fn(&Pt) -> i64),
    Pair(fn(&Pt) -> i64, i64),
    No,
}
fn both<A, F: Fn(&A) -> i64, G: Fn(&A) -> i64>(a: A, f: F, g: G) -> i64 {
    f(&a) * 100 + g(&a)
}
fn opt<F: Fn(&Pt) -> i64>(f: Maybe<F>) -> i64 {
    match f {
        Maybe::Yes(f) => f(&Pt { x: 1, y: 2 }),
        Maybe::No => 0,
    }
}
enum Maybe<T> {
    Yes(T),
    No,
}
fn chain<T, A: Fn(T) -> U, U, B: Fn(U) -> V, V>(t: T, a: A, b: B) -> V {
    b(a(t))
}
fn ret_fn(k: i64) -> fn(&Pt) -> i64 {
    if k == 0 {
        return |p| p.x;
    }
    if k == 1 { |p| p.y } else { |p| p.x * p.y }
}
fn twice<A, F: Fn(A, A) -> A, G: Fn(i64) -> A>(f: F, g: G) -> A {
    f(g(1), g(2))
}
fn main() {
    let b = Btn { cb: |x| x.wrapping_mul(3), alt: |p| p.x - p.y };
    p((b.cb)(5) + (b.alt)(&Pt { x: 9, y: 2 }));
    let l = [Act::Go(|p| p.x), Act::Pair(|p| p.y, 5), Act::No];
    for i in 0..3 {
        p(match l[i] {
            Act::Go(f) => f(&Pt { x: 7, y: 8 }),
            Act::Pair(f, k) => f(&Pt { x: 7, y: 8 }) * k,
            Act::No => 0,
        });
    }
    p(both(Pt { x: 1, y: 2 }, |q| q.x, |q| q.y));
    p(both(Pt { x: 1, y: 2 }, (|q| q.x), { |q| q.y }));
    p(opt(Maybe::Yes(|q: &Pt| q.x + q.y)));
    let fs: [fn(&Pt) -> i64; 2] = [|q| q.x, |q| q.y];
    p(fs[0](&Pt { x: 3, y: 4 }) * fs[1](&Pt { x: 3, y: 4 }));
    let tup: (fn(&Pt) -> i64, u8) = (|q| q.y, 1);
    p((tup.0)(&Pt { x: 3, y: 4 }));
    for i in 0..3 {
        p(ret_fn(i)(&Pt { x: 3, y: 4 }));
    }
    nl();
    p(chain(3u8, |x| Pt { x: x as i64, y: 1 }, |q| q.x + q.y));
    p(chain(Pt { x: 5, y: 6 }, |q| (q.y, q.x), |(a, b)| a * 10 + b));
    let mut acc = [0i64; 3];
    let mut i = 0;
    let mut add = |v| {
        acc[i] = v;
        i += 1;
    };
    add(5);
    add(6);
    p(acc[0] + acc[1] * 10 + i as i64 * 100);
    let max = |a, b| if a > b { a } else { b };
    p(max(3, 9i64));
    let zero = || 0;
    let z: u8 = zero();
    p(z as i64);
    let pt = |x, y| Pt { x, y };
    p(pt(1, 2).y);
    let sw = |(a, b)| (b, a);
    let (c, d): (i64, u8) = sw((1, 2));
    p(c * 10 + d as i64);
    let idx = |a: &[i64], i| a[i];
    p(idx(&[1, 2, 3], 2));
    let sh = |x: u32, n| x << n;
    p(sh(3, 4u8) as i64);
    let eq = |x, y| x == y || x != 3;
    p(eq(3i64, 3) as i64);
    let bb = |x: bool, y| x && y;
    p(bb(true, false) as i64);
    nl();
    // A written type settles the bound's type before the body is checked.
    p(twice(|x: (i64, i64), y| (x.0 + y.0, y.1), |n| (n, n * 5)).1);
    p(twice(|x, y| -> (i64, i64) { (x.0 + y.0, y.1) }, |n| (n, n * 7)).1);
    p(twice(|x: &str, y| if y.len() > 9 { x } else { y }, |_| "abc").len() as i64);
}
