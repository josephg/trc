// Temporaries in the arguments of assertions: those of `assert!` drop with the condition, those of `assert_eq!` at the
// end of the call, also where it is a tail expression or an operand (its body is a block with the rules of edition
// 2024); those of `matches!` like any others of a `match`.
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
// Prints its number when it is dropped.
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {
        put(b'~');
        p(self.0);
    }
}

impl D {
    fn num(&self) -> i64 {
        self.0
    }
    fn same(&self, o: &D) -> bool {
        self.0 == o.0
    }
}
fn make(n: i64) -> D {
    p(n);
    D(n)
}
macro_rules! twice {
    ($e:expr) => {
        $e.num() + $e.num()
    };
}
macro_rules! check {
    ($a:expr, $b:expr) => {
        assert!($a.num() == $b.num());
        p(0);
        assert_eq!($a.num(), $b.num());
    };
}
fn tail(n: i64) {
    let _l = D(90);
    assert_eq!(make(n).num(), n)
}
fn tail_bool(n: i64) -> bool {
    let _l = D(91);
    matches!(make(n).num(), 1..=5)
}
fn main() {
    assert!(make(1).num() == 1);
    nl();
    assert!(make(1).same(&make(1)), "same");
    nl();
    assert_eq!(make(1).num(), make(2).num() - 1);
    nl();
    assert_ne!(make(3).num(), { let d = make(4); d.num() });
    nl();
    debug_assert!(make(5).num() > 1 && make(6).num() > 1);
    nl();
    check!(make(7), make(7));
    nl();
    tail(8);
    nl();
    let u = (assert_eq!(make(1).num(), 1), p(0), make(2).num(), assert_ne!(make(3).num(), 1), p(0));
    p(match u { ((), (), n, (), ()) => n });
    nl();
    p(tail_bool(4) as i64);
    nl();
    p(matches!(make(9), D(9)) as i64);
    p(matches!(make(9).num(), 1 | 2) as i64);
    nl();
    if matches!(&make(10), D(n) if *n == 10) {
        p(-1);
    }
    nl();
    p(twice!(make(11)));
    nl();
    let d = make(12);
    assert!(matches!(d, D(_)));
    assert_eq!(d.num(), 12);
    p(-2);
}
