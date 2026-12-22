// SPEC 11.4. Recursion: through fn pointers, through a struct that holds one, and of generic fns that pass
// closures on.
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
struct Rec {
    f: fn(Rec, i64) -> i64,
    base: i64,
}
enum Tree<'a> {
    Leaf(i64),
    Node(&'a Tree<'a>, &'a Tree<'a>),
}
fn fact(n: i64) -> i64 {
    // The closure calls the fn it is in.
    let step = |m: i64| if m == 0 { 1 } else { m * fact(m - 1) };
    step(n)
}
fn even(n: i64, odd: fn(i64) -> bool) -> bool {
    if n == 0 {
        true
    } else {
        odd(n - 1)
    }
}
fn is_odd(n: i64) -> bool {
    if n == 0 {
        false
    } else {
        even(n - 1, is_odd)
    }
}
fn walk<F: FnMut(i64)>(t: &Tree, f: &mut F) {
    match *t {
        Tree::Leaf(n) => f(n),
        Tree::Node(l, r) => {
            walk(l, f);
            walk(r, f);
        }
    }
}
fn fold<T, F: Fn(T, T) -> T + Copy, G: Fn(i64) -> T + Copy>(t: &Tree, f: F, g: G) -> T {
    match *t {
        Tree::Leaf(n) => g(n),
        Tree::Node(l, r) => f(fold(l, f, g), fold(r, f, g)),
    }
}
fn hanoi(n: i64, from: u8, to: u8, via: u8, f: &mut Moves) {
    if n > 0 {
        hanoi(n - 1, from, via, to, f);
        (f.on)(&mut f.count, from, to);
        hanoi(n - 1, via, to, from, f);
    }
}
struct Moves {
    on: fn(&mut i64, u8, u8),
    count: i64,
}
fn iterate(n: i64, f: fn(i64) -> i64, x: i64) -> i64 {
    if n == 0 {
        x
    } else {
        iterate(n - 1, f, f(x))
    }
}
fn main() {
    p(fact(10));
    p(is_odd(7) as i64 * 10 + is_odd(8) as i64);
    let r = Rec {
        f: |r, n| {
            if n < 2 {
                n + r.base
            } else {
                (r.f)(r, n - 1) + (r.f)(r, n - 2)
            }
        },
        base: 0,
    };
    p((r.f)(r, 15));
    let r1 = Rec { base: 1, ..r };
    p((r1.f)(r1, 5));
    p(iterate(5, |x| x * 2 + 1, 1));
    nl();
    let (a, b, c) = (Tree::Leaf(3), Tree::Leaf(4), Tree::Leaf(5));
    let ab = Tree::Node(&a, &b);
    let abc = Tree::Node(&ab, &c);
    let t = Tree::Node(&abc, &ab);
    let mut sum = 0;
    let mut n = 0;
    walk(&t, &mut |x| {
        sum = sum * 10 + x;
        n += 1;
    });
    p(sum);
    p(n);
    let k = 2;
    p(fold(&t, |x, y| x * k + y, |n| n));
    p(fold(
        &t,
        |x: (i64, i64), y| (x.0 + y.0, if x.1 > y.1 { x.1 } else { y.1 }),
        |n| (1, n),
    )
    .0);
    p(fold(&t, |x, y| if x > y { x + 1 } else { y + 1 }, |_| 0u8) as i64);
    let mut m = Moves {
        on: |n, from, to| {
            *n += 1;
            put(from);
            put(to);
        },
        count: 0,
    };
    hanoi(3, b'a', b'c', b'b', &mut m);
    put(b' ');
    p(m.count);
    nl();
}
