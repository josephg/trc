// SPEC 11.4. `return` leaves the closure only; results of blocks, matches and diverging bodies.
extern "C" {
    fn putchar(c: i32) -> i32;
    fn exit(c: i32) -> !;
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

enum E {
    A(i64),
    B { x: i64, y: i64 },
    C,
}
fn call<R, F: FnOnce(i64) -> R>(x: i64, f: F) -> R {
    f(x)
}
fn outer(x: i64) -> i64 {
    let r = call(x, |y| {
        if y > 5 {
            return y * 2;
        }
        y + 1
    });
    if r > 20 {
        return -1;
    }
    call(r, |r| return r + 1000)
}
fn or_else<F: FnOnce() -> i64>(x: i64, f: F) -> i64 {
    match x {
        0 => f(),
        _ => x,
    }
}
fn pick(e: E) -> i64 {
    let f = |e: E| match e {
        E::A(n) if n > 10 => n,
        E::A(n) => return -n,
        E::B { x, y } => {
            let z = x * y;
            z + 1
        }
        E::C => 0,
    };
    f(e)
}
fn never() -> ! {
    unsafe { exit(3) }
}
fn main() {
    p(outer(1));
    p(outer(6));
    p(outer(11));
    nl();
    // `return` with and without a value, from a loop in a match in a block.
    let mut n = 0;
    let mut f = |x: i64| {
        if x == 0 {
            return;
        }
        n += x;
        loop {
            n += 1;
            if n % 4 == 0 {
                return;
            }
        }
    };
    f(0);
    f(3);
    f(2);
    p(n);
    let g = |x: i64| -> i64 {
        let y = match x {
            1 => 10,
            2 => return 20,
            _ => {
                let t = if x > 5 { return 50 } else { x };
                t + 1
            }
        };
        y + 1
    };
    p(g(1) + g(2) * 100);
    p(g(3));
    p(g(7));
    p(pick(E::A(11)));
    p(pick(E::A(4)));
    p(pick(E::B { x: 3, y: 4 }));
    p(pick(E::C));
    nl();
    // A body that never returns fits any result type, by coercion.
    p(or_else(5, || never()));
    p(or_else(0, || 9));
    let give_up = |c: bool| -> i64 {
        if c {
            never();
        }
        4
    };
    p(give_up(false));
    // Bodies without braces: everything to the right belongs to the closure.
    let h = |x: i64| x + 1 << 2;
    p(h(1));
    let b = |x: bool, y: bool| x && !y || y && !x;
    p(b(true, false) as i64 + b(true, true) as i64);
    let u = || ();
    u();
    let mut k = 1;
    let mut s = || k = k + 5;
    s();
    p(k);
    let c = |x: i64| if x > 0 { 1 } else { -1 };
    p(c(5) + c(-5) * 3);
    let l = |x: u8| x as i64 * 2;
    p(l(200));
    let neg = |x: i64| -x;
    let r = |x: &i64| *x;
    p(neg(4) + r(&5));
    nl();
}
