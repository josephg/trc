// `ident` arguments name fns, types, fields, methods, variants, modules, locals and parameters.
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

macro_rules! getter {
    ($name:ident, $field:ident, $t:ty) => {
        fn $name(&self) -> $t {
            self.$field
        }
    };
}
macro_rules! record {
    ($m:ident :: $s:ident { $($f:ident / $g:ident : $t:ty = $v:expr),* }) => {
        mod $m {
            pub struct $s {
                $(pub $f: $t,)*
            }
            impl $s {
                pub fn new() -> $s {
                    $s { $($f: $v),* }
                }
                $(
                    pub fn $f(&self) -> $t {
                        self.$f
                    }
                    pub fn $g(&mut self, $f: $t) {
                        self.$f = $f;
                    }
                )*
            }
        }
    };
}
macro_rules! variants {
    ($e:ident: $($v:ident)*) => {
        #[derive(Clone, Copy)]
        enum $e {
            $($v),*
        }
        impl $e {
            fn code(self) -> i64 {
                match self {
                    $($e::$v => $e::$v as i64 * 10,)*
                }
            }
        }
    };
}
macro_rules! function {
    ($f:ident($($a:ident),*) = $e:expr) => {
        fn $f($($a: i64),*) -> i64 {
            $e
        }
    };
}
macro_rules! bind {
    ($v:ident, $e:expr) => {
        let $v = $e;
    };
    (mut $v:ident, $e:expr) => {
        let mut $v = $e;
    };
}
macro_rules! invoke {
    ($x:ident.$m:ident($($a:expr),*)) => {
        $x.$m($($a),*)
    };
    ($f:ident($($a:expr),*)) => {
        $f($($a),*)
    };
}
record!(shape::Rect { width/set_width: i64 = 3, height/set_height: i64 = 4, tag/set_tag: u8 = b'r' });
variants!(Dir: North East South West);
function!(area(w, h) = w * h);
function!(seven() = 7);
struct Pair {
    first: i64,
    second: u8,
}
impl Pair {
    getter!(one, first, i64);
    getter!(two, second, u8);
}
fn main() {
    let mut r = shape::Rect::new();
    p(area(r.width(), r.height()));
    r.set_width(10);
    invoke!(r.set_height(11));
    p(r.width);
    p(invoke!(r.height()));
    p(invoke!(area(r.width, r.height)));
    p(invoke!(seven()));
    r.set_tag(b'q');
    p(r.tag() as i64);
    nl();
    p(Dir::North.code());
    p(Dir::West.code());
    let d = Dir::South;
    p(invoke!(d.code()) + Dir::East.code());
    nl();
    bind!(a, 5);
    bind!(mut b, a + 1);
    b += a;
    p(b);
    bind!(b, b * 2);
    p(b);
    let q = Pair { first: 8, second: 9 };
    p(q.one() * q.two() as i64);
    nl();
}
