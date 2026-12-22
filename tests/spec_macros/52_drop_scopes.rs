// Guards made by macros: with a hidden name they live to the end of the block of the call, several in reverse order;
// early exits written in macros drop them.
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

macro_rules! defer {
    ($n:expr) => {
        let _guard = D($n);
    };
}
macro_rules! scoped {
    ($n:expr, $b:block) => {{
        let _guard = D($n);
        $b
    }};
}
macro_rules! both {
    ($a:expr, $b:expr) => {
        defer!($a);
        defer!($b);
    };
}
macro_rules! drop_now {
    ($e:expr) => {
        let _ = $e;
    };
}
macro_rules! check {
    ($c:expr, $r:expr) => {
        if !$c {
            defer!(99);
            return $r;
        }
    };
}
macro_rules! attempt {
    ($e:expr) => {
        match $e {
            Res::Ok(x) => x,
            Res::Err(e) => return Res::Err(e),
        }
    };
}
macro_rules! each {
    ($i:ident in $n:expr; $l:lifetime $b:block) => {
        $l: for $i in 0..$n {
            defer!($i as i64 + 10);
            $b
        }
    };
}
macro_rules! wrapper {
    ($($n:ident($($f:ident),+) $k:expr;)*) => {
        $(
            struct $n {
                $($f: D),+
            }
            impl Drop for $n {
                fn drop(&mut self) {
                    p($k $(+ self.$f.0)+);
                }
            }
        )*
    };
}
wrapper! {
    One(a) 100;
    Three(x, y, z) 200;
}
enum Res {
    Ok(D),
    Err(D),
}
fn early(n: i64) -> i64 {
    both!(1, 2);
    check!(n > 0, { p(5); -1 });
    defer!(3);
    check!(n > 1, n * 7);
    4
}
fn step(n: i64) -> Res {
    if n > 0 { Res::Ok(D(n)) } else { Res::Err(D(60)) }
}
fn chain(n: i64) -> Res {
    let a = attempt!(step(n));
    let b = attempt!(step(n - 1));
    p(a.0 * 10 + b.0);
    Res::Ok(a)
}
fn main() {
    for i in 0..3 {
        p(early(i));
        nl();
    }
    let _guard = D(40);
    p(scoped!(41, { p(_guard.0); defer!(42); 43 }));
    nl();
    each!(i in 5; 'l {
        if i == 1 {
            continue 'l;
        }
        if i == 3 {
            break 'l;
        }
        p(i);
    });
    nl();
    for i in 0..3 {
        match chain(i) {
            Res::Ok(d) => p(d.0),
            Res::Err(d) => p(-d.0),
        }
        nl();
    }
    let _w = Three { x: D(1), y: D(2), z: D(3) };
    drop_now!(One { a: D(4) });
    nl();
}
