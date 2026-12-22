// Macro calls as types: in signatures, fields, generic arguments, casts, impl headers, bounds of other macros.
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

struct Opt2<T>(T, bool);
macro_rules! word {
    () => {
        i64
    };
}
macro_rules! opt {
    ($t:ty) => {
        Opt2<$t>
    };
}
macro_rules! tuple {
    ($($t:ty),*) => {
        ($($t,)*)
    };
}
macro_rules! grid {
    ($t:ty; $n:literal x $m:literal) => {
        [[$t; $m]; $n]
    };
}
macro_rules! func {
    ($($a:ty),* => $r:ty) => {
        fn($($a),*) -> $r
    };
}
macro_rules! reference {
    ($l:lifetime $t:ty) => {
        &$l $t
    };
    ($t:ty) => {
        &$t
    };
}
macro_rules! select {
    (small) => { u8 };
    (large) => { i64 };
    (pair $a:tt $b:tt) => { (select!($a), select!($b)) };
}
struct Board<'a> {
    cells: grid!(u8; 2 x 3),
    name: reference!('a word![]),
    op: func!(word!(), word!() => word!()),
}
trait Size {
    fn size(&self) -> word!();
}
impl Size for select!(small) {
    fn size(&self) -> i64 {
        1
    }
}
impl Size for select![pair small large] {
    fn size(&self) -> i64 {
        self.0 as i64 + self.1
    }
}
impl<T: Size> Size for opt!(T) {
    fn size(&self) -> word! {} {
        if self.1 { self.0.size() } else { 0 }
    }
}
type Row = tuple!(word!(), select!(small));
static ROWS: reference!('static [Row; 2]) = &[(1, 2), (3, 4)];
const N: word!() = 6;
fn add(a: i64, b: i64) -> i64 {
    a + b
}
fn mix(r: &tuple!(i64, u8), f: func!(i64, i64 => i64)) -> word!() {
    f(r.0, r.1 as word!())
}
fn main() {
    let k: word!() = 40;
    let b = Board { cells: [[1, 2, 3], [4, 5, 6]], name: &k, op: add };
    p((b.op)(b.cells[1][2] as i64, *b.name));
    p(core::mem::size_of::<grid!(u16; 4 x 5)>() as i64);
    p(core::mem::size_of::<tuple!()>() as i64);
    nl();
    let o: opt!(select!(pair small large)) = Opt2((3, 4), true);
    p(o.size());
    p(Opt2(Opt2(5u8, false), true).size());
    p(<select!(small) as Size>::size(&9));
    p(mix(&ROWS[1], add) + N);
    p(300i64 as select!(small) as word!());
    let f = |x: word!()| -> word!() { x * 2 };
    p(f(4));
    nl();
}
