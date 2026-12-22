// SPEC 11.5 and 7. Statics never drop. A const is a new value at every use, which drops like any other.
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

const C: D = D(5);
const PAIR: (D, i64) = (D(6), 7);
const LIST: [D; 2] = [D(8), D(9)];
static S: D = D(1);
static T: [D; 2] = [D(2), D(3)];
static mut M: D = D(4);
struct Cfg {
    d: D,
    n: i64,
}
impl Cfg {
    const BASE: Cfg = Cfg { d: D(10), n: 11 };
    fn eat(self) -> i64 {
        put(b'e');
        self.n
    }
}
trait Named {
    const NAME: D;
    fn name() -> i64 {
        Self::NAME.0
    }
}
impl Named for u8 {
    const NAME: D = D(12);
}
fn val(d: &D) -> i64 {
    d.0
}
fn main() {
    p(S.0 + T[1].0);
    p(val(&S));
    unsafe {
        M = D(20);
        put(b'.');
        M = D(M.0 + 1);
    }
    nl();
    {
        let _a = C;
        let _b = C;
        put(b'.');
    }
    nl();
    // Used as a place, the value is a temporary.
    p(C.0);
    let n = PAIR.1;
    put(b'.');
    p(val(&C) + n);
    put(b';');
    p(LIST[1].0);
    let r = &C;
    put(b'.');
    p(r.0);
    C;
    let _ = C;
    put(b'.');
    nl();
    p(Cfg::BASE.eat());
    let c = Cfg { n: 1, ..Cfg::BASE };
    put(b'.');
    p(c.d.0);
    p(Cfg::BASE.n);
    put(b';');
    p(u8::name());
    p(<u8 as Named>::NAME.0);
    nl();
    for _ in 0..2 {
        let l = LIST;
        p(l[0].0);
    }
    nl();
}
