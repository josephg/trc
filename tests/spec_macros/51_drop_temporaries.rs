// When the temporaries of arguments drop: with `match $e`, with `let x = $e`, with `$e` as a statement and with a
// borrow that extends their life.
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
    fn n(&self) -> i64 {
        self.0
    }
    fn me(&self) -> &D {
        self
    }
}
fn make(n: i64) -> D {
    p(n);
    D(n)
}
macro_rules! by_match {
    ($e:expr, $f:expr) => {
        match $e {
            x => {
                p($f);
                x.n()
            }
        }
    };
}
macro_rules! by_let {
    ($e:expr, $f:expr) => {{
        let x = $e;
        p($f);
        x.n()
    }};
}
macro_rules! by_ref {
    ($e:expr, $f:expr) => {{
        let x = &$e;
        p($f);
        x.n()
    }};
}
macro_rules! tail {
    ($e:expr) => {{
        let _l = D(80);
        $e
    }};
}
macro_rules! statements {
    ($($e:expr),*) => {
        $($e;)*
    };
}
macro_rules! bind {
    ($x:ident = $e:expr) => {
        let $x = $e;
    };
}
macro_rules! ignore {
    ($e:expr) => {
        let _ = $e;
    };
}
macro_rules! if_some {
    ($e:expr) => {
        if $e.n() > 0 { p(70) } else { p(71) }
    };
}
fn main() {
    // `me()` borrows from a temporary: only `match` keeps it alive.
    p(by_match!(make(1).me(), 50));
    nl();
    p(by_match!(make(2), 51) + by_let!(make(3), 52));
    nl();
    p(by_ref!(make(4), 53));
    nl();
    p(by_ref!(D(make(5).n() + 1), 54));
    nl();
    p(tail!(make(6)).n());
    nl();
    p(tail!(make(7).n()));
    nl();
    statements!(make(8), make(9).n(), D(10));
    nl();
    bind!(a = make(11));
    bind!(b = &make(12));
    ignore!(make(13));
    ignore!(a);
    ignore!(&make(14));
    p(b.n());
    nl();
    if_some!(make(15));
    if_some!(D(-15));
    nl();
    p({
        bind!(c = make(16));
        c.n()
    });
    nl();
}
