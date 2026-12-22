// `path` arguments as types, values, constructors, patterns, traits and callees.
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

mod geo {
    pub mod deep {
        pub fn five() -> i64 {
            5
        }
        pub const SIX: i64 = 6;
    }
    #[derive(Clone, Copy)]
    pub struct P2 {
        pub x: i64,
        pub y: i64,
    }
    pub struct W<T>(pub T);
    pub enum Kind {
        A,
        B(i64),
        C { n: i64 },
    }
    pub trait Area {
        fn area(&self) -> i64;
        fn twice(&self) -> i64 {
            self.area() * 2
        }
    }
}
macro_rules! call {
    ($f:path) => { $f() };
    ($f:path, $($a:expr),*) => { $f($($a),*) };
}
macro_rules! value {
    ($v:path) => { $v + 0 };
}
macro_rules! build {
    // `$t { .. }` would not do: a `path` argument is a whole expression there.
    ($($t:ident)::+ { $($f:ident = $e:expr),* }) => { $($t)::+ { $($f: $e),* } };
}
macro_rules! name {
    ($t:path) => { $t };
}
macro_rules! implement {
    ($tr:path, $f:ident => $($t:path = $e:expr),*) => {
        $(
            impl $tr for $t {
                fn $f(&self) -> i64 {
                    let me = self;
                    $e(me)
                }
            }
        )*
    };
}
macro_rules! bounded {
    ($n:ident: $b:path) => {
        fn $n<T: $b>(t: &T) -> i64 {
            t.twice()
        }
    };
}
macro_rules! open {
    ($e:expr, $u:path, $t:path, $s:path) => {
        match $e {
            $u => 1,
            $t(n) => n,
            $s { n } => n * 2,
        }
    };
}
fn p2_area(q: &geo::P2) -> i64 {
    q.x * q.y
}
fn w_area(w: &geo::W<i64>) -> i64 {
    w.0
}
implement!(geo::Area, area => geo::P2 = p2_area, crate::geo::W<i64> = w_area);
bounded!(double: self::geo::Area);
type Point = name!(geo::P2);
fn kind(k: geo::Kind) -> i64 {
    open!(k, geo::Kind::A, geo::Kind::B, geo::Kind::C)
}
fn main() {
    p(call!(geo::deep::five));
    p(call!(crate::geo::deep::five));
    p(call!(p2_area, &geo::P2 { x: 2, y: 3 }));
    p(value!(geo::deep::SIX));
    p(value!(i64::MAX) % 10);
    nl();
    let q: Point = build!(geo::P2 { x = 4, y = 5 });
    p(double(&q));
    p(double(&geo::W(11)));
    let w = call!(geo::W, 12);
    p(w.0);
    let v = call!(geo::W::<u8>, 13);
    p(v.0 as i64);
    p(core::mem::size_of::<name!(geo::W<u16>)>() as i64);
    nl();
    p(kind(geo::Kind::A));
    p(kind(call!(geo::Kind::B, 14)));
    p(kind(build!(geo::Kind::C { n = 15 })));
    nl();
}
