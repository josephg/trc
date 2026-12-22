// Types that only later code, or the callee's bounds, tell.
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
fn call<A, R, F: Fn(A) -> R>(f: F, a: A) -> R {
    f(a)
}
fn call_last<A: Copy, R, F: Fn(A, A) -> R>(f: F, a: A) -> (A, R) {
    (a, f(a, a))
}
fn two<A, B, F: Fn(&A) -> B, G: Fn(B) -> i64>(a: A, f: F, g: G) -> i64 {
    g(f(&a))
}
struct Q {
    v: [i64; 3],
}
trait Step: Fn(i64) -> i64 {
    fn twice(&self, x: i64) -> i64 {
        self(self(x))
    }
}
impl<F: Fn(i64) -> i64> Step for F {}
fn step<S: Step>(s: S) -> i64 {
    s.twice(5) + s(1)
}
fn main() {
    let f = |x| x;
    p(f(3));
    let add = |a, b| a + b;
    p(add(1u8, 2) as i64);
    let less = |a, b| a < b;
    p(less(1i64, 2) as i64);
    let bits = |a: i32, b: i32| !(a & b | 1);
    p(bits(6i32, 3) as i64);
    let flags = |a, b| a & b;
    p(flags(true, false) as i64);
    let c = |x| x as i64;
    p(c(200u8));
    let neg = |x: i32| -x;
    p(neg(4) as i64);
    nl();
    // Members are only known because the argument that follows is looked at first.
    p(call(|q| q.v[1] + q.v.len() as i64, Q { v: [1, 2, 3] }));
    p(call(|q: &Q| q.v[2], &Q { v: [1, 2, 3] }));
    p(call_last(|a, b| a[0] + b[1], [3i64, 4]).1);
    p(two(Q { v: [5, 6, 7] }, |q| (q.v[0], q.v[2]), |(a, b)| a * b));
    p(step(|x| x * 3));
    p(call(|(a, b): (i64, u8)| a + b as i64, (1, 2)));
    p(call(|a: [i64; 3]| a[0] * a[2], [4, 5, 6]));
    nl();
    // Results.
    let r = |x: i64| -> i64 {
        if x > 3 {
            return 1;
        }
        x * 2
    };
    p(r(3) + r(4));
    let r = |x: i64| {
        if x > 3 {
            return [x; 4];
        }
        [0; 4]
    };
    p(r(3)[1] + r(4)[3]);
    let e = |x: i64| {
        let mut i = 0;
        loop {
            i += 1;
            if i * i > x {
                return i;
            }
        }
    };
    p(e(50));
    let s = |b: bool| if b { "yes" } else { "no" };
    p(s(true).len() as i64 * 10 + s(false).len() as i64);
    let unit = |x: &mut i64| *x += 1;
    let mut n = 1;
    unit(&mut n);
    p(n);
    let v = {
        let k = 4i64;
        move |x| x + k
    };
    p(v(1));
    nl();
}
