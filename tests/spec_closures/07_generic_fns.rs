// SPEC 11.4. Closures passed to generic functions, through them, and returned from them.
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

fn same<F>(f: F) -> F {
    f
}
fn first<A, B>(a: A, _b: B) -> A {
    a
}
fn choose<T>(c: bool, a: T, b: T) -> T {
    if c {
        a
    } else {
        b
    }
}
fn twice<T, F: Fn(T) -> T>(f: F, t: T) -> T {
    f(f(t))
}
fn compose<A, B, C, F: Fn(A) -> B, G: Fn(B) -> C>(f: F, g: G, a: A) -> C {
    g(f(a))
}
fn level3<F: Fn(i64) -> i64>(f: F, n: i64) -> i64 {
    f(n) + 1
}
fn level2<F: Fn(i64) -> i64>(f: F, n: i64) -> i64 {
    level3(f, n) * 2
}
fn level1<F: Fn(i64) -> i64>(f: F, n: i64) -> i64 {
    level2(f, n) + 3
}
fn map<T: Copy, U: Copy, F: Fn(T) -> U>(v: [T; 3], f: F) -> [U; 3] {
    [f(v[0]), f(v[1]), f(v[2])]
}
fn all<T, F: Fn(&T) -> bool>(v: &[T], f: F) -> bool {
    for i in 0..v.len() {
        if !f(&v[i]) {
            return false;
        }
    }
    true
}
fn sort_by<T: Copy, F: FnMut(&T, &T) -> bool>(v: &mut [T], mut less: F) {
    for i in 1..v.len() {
        let mut j = i;
        while j > 0 && less(&v[j], &v[j - 1]) {
            let t = v[j];
            v[j] = v[j - 1];
            v[j - 1] = t;
            j -= 1;
        }
    }
}
fn show(v: &[i64]) {
    for i in 0..v.len() {
        p(v[i]);
    }
}
fn main() {
    let k = 3i64;
    let f = same(|x: i64| x + k);
    p(f(1));
    p(same(same(f))(2));
    p(first(|| 7, f)());
    let c = |x: i64| x * k;
    let one = choose(true, c, c);
    p(one(5));
    p(twice(f, 0));
    p(twice(|b: bool| !b, true) as i64);
    p(twice(|t: (i64, i64)| (t.1, t.0 + t.1), (1, 1)).1);
    nl();
    p(compose(|x: u8| x as i64 * 2, |y| y > 9, 5) as i64);
    p(compose(|x: u8| (x, x + 1), |t| t.0 as i64 * 100 + t.1 as i64, 5));
    p(compose(f, c, 2));
    p(compose(|x| x, |x: i64| x - 1, 1));
    p(level1(|x| x * x, 5));
    p(level1(f, 5));
    show(&map([1i64, 2, 3], |x| x * k));
    show(&map(map([1i64, 2, 3], |x| x as u8), |x| x as i64 + 100));
    nl();
    let lim = 4;
    p(all(&[1, 2, 3], |x| *x < lim) as i64);
    p(all(&[1, 2, 3, 4], |x| *x < lim) as i64);
    let mut v = [3i64, 1, 4, 1, 5, 9, 2, 6];
    sort_by(&mut v, |a, b| *a < *b);
    show(&v);
    let mut n = 0;
    sort_by(&mut v, |a, b| {
        n += 1;
        *a % 3 > *b % 3 || (*a % 3 == *b % 3 && *a < *b)
    });
    show(&v);
    p(n);
    nl();
}
