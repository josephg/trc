// Assertions that hold: evaluated once, in order; messages are not evaluated; as expressions of type `()`, in fns,
// closures, macros and arms.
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

fn t(n: i64) -> i64 {
    p(n);
    n
}
macro_rules! check_all {
    ($($a:expr => $b:expr),* $(,)?) => {
        $(assert_eq!($a, $b);)*
    };
}
macro_rules! ensure {
    ($c:expr) => {
        ensure!($c, "failed")
    };
    ($c:expr, $m:literal) => {
        assert!($c, $m)
    };
}
struct S {
    v: [u8; 3],
}
impl S {
    fn get(&self, i: usize) -> u8 {
        debug_assert!(i < 3, "index");
        self.v[i]
    }
}
fn never(n: i64) -> ! {
    p(n);
    panic!("never")
}
fn sign(x: i64) -> i64 {
    match x {
        1..=9 => 1,
        0 => 0,
        -9..=-1 => -1,
        _ => unreachable!("out of range"),
    }
}
fn either(b: bool, x: i64) -> i64 {
    if b {
        x
    } else if x > 1000 {
        todo!()
    } else if x < -1000 {
        unimplemented!("small")
    } else {
        assert!(!b);
        2 * x
    }
}
fn main() {
    assert!(t(1) == 1);
    assert!(t(2) < t(3), "in order");
    assert_eq!(t(4), t(4));
    assert_eq!(t(5), t(2) + t(3), "sum");
    assert_ne!(t(6), t(7));
    assert_ne!(t(6), t(7), "different",);
    nl();
    debug_assert!(t(1) == 1);
    debug_assert_eq!(t(2), 2);
    debug_assert_ne!(t(2), 3, "text");
    assert_eq!(b'a', 97);
    assert_eq!('a', 'a');
    assert_eq!(true, !false);
    assert!(true, "with {{braces}}");
    nl();
    check_all!(1 + 1 => 2, t(3) => 3,);
    ensure!(t(8) > 7);
    ensure!(t(9) > 8, "nine");
    let u: () = assert!(true);
    let f = |x: i64| assert_ne!(x, 0);
    f(1);
    p(match u { () => 1 });
    nl();
    let s = S { v: [7, 8, 9] };
    p(s.get(2) as i64);
    p(sign(5) * 100 + sign(0) + sign(-3));
    p(either(true, 5000) + either(false, 4));
    // Precedence: the argument is one operand.
    let (a, b) = (true, false);
    assert!(a || b);
    assert!(!(a && b));
    assert!(match 3 { 3 => true, _ => false });
    assert!({ let q = 4; q == 4 });
    let r = &5;
    assert_eq!(*r, 5);
    if b {
        never(1);
    }
    nl();
}
