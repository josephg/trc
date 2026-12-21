// Evaluation order, aliasing and copy timing. Prints the trace.
extern "C" {
    fn putchar(c: i32) -> i32;
}

fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn print_u64(n: u64) {
    if n >= 10 {
        print_u64(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn print_i64(n: i64) {
    if n < 0 {
        put(b'-');
        print_u64((n as u64).wrapping_neg());
    } else {
        print_u64(n as u64);
    }
}
// Prints `n` and a separating space.
fn p(n: i64) {
    print_i64(n);
    put(b' ');
}
fn nl() {
    put(b'\n');
}
#[derive(Clone, Copy)]
struct Tri {
    a: i64,
    b: i64,
    c: i64,
}

fn t(n: i64) -> i64 {
    p(n);
    n
}
fn u(n: usize) -> usize {
    p(n as i64);
    n
}
fn three(a: i64, b: i64, c: i64) -> i64 {
    a * 100 + b * 10 + c
}

impl Tri {
    fn m(&self, x: i64) -> i64 {
        self.a + x
    }
    fn make(n: i64) -> Tri {
        p(n);
        Tri { a: n, b: 0, c: 0 }
    }
}

fn slot<'a>(a: &'a mut [i64; 4], i: usize) -> &'a mut i64 {
    p(900 + i as i64);
    &mut a[i]
}

fn main() {
    let mut arr = [0i64; 4];
    // Arguments and operands left to right.
    t(three(t(1), t(2), t(3)));
    t(t(4) + t(5) * t(6));
    // Fields in source order, not declaration order.
    let s = Tri { c: t(7), a: t(8), b: t(9) };
    t(s.a * 100 + s.b * 10 + s.c);
    nl();
    // Assignment: right side first, then the place.
    arr[u(1)] = t(2);
    *slot(&mut arr, 2) = t(3);
    arr[u(1)] += t(4);
    *slot(&mut arr, 2) *= t(5);
    p(arr[1]);
    p(arr[2]);
    nl();
    // Receiver, then arguments; indexed base, then index.
    t(Tri::make(10).m(t(11)));
    let v = [t(1), t(2), t(3)][u(2)];
    t(v);
    nl();
    // Operand values are read when evaluated, not when the operator runs.
    let mut x = 1;
    let y = x + {
        x = 5;
        x
    };
    p(y);
    p(three(x, { x = 7; x }, x));
    let mut q = Tri { a: 1, b: 2, c: 3 };
    q = Tri { a: q.b, b: q.c, c: q.a };
    p(three(q.a, q.b, q.c));
    let old = q;
    q.a = 9;
    p(old.a);
    let mut pr = (1i64, 2i64);
    pr = (pr.1, pr.0);
    p(pr.0 * 10 + pr.1);
    arr = [arr[3], arr[2], arr[1], arr[0]];
    p(arr[1]);
    p(arr[2]);
    nl();
    // Comparison operands in order; short circuit skips.
    let b = (t(1) < t(2)) & (t(4) < t(3)) & (t(5) == t(5));
    p(b as i64);
    let r = t(1) > t(2) && t(9) == t(9);
    p(r as i64);
    for i in t(0)..t(2) {
        p(i + 20);
    }
    nl();
}
