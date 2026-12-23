// Macro calls among the items of impls, traits and `extern` blocks.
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

macro_rules! consts {
    ($($n:ident = $e:expr),*) => {
        $(pub const $n: i64 = $e;)*
    };
}
macro_rules! methods {
    ($($(#[$m:meta])* $v:vis fn $n:ident($($s:tt)*) -> $t:ty $b:block)*) => {
        $($(#[$m])* $v fn $n($($s)*) -> $t $b)*
    };
}
macro_rules! get_set {
    ($($f:ident $s:ident: $t:ty),*) => {
        $(
            fn $f(&self) -> $t {
                self.$f
            }
            fn $s(&mut self, v: $t) -> &mut Self {
                self.$f = v;
                self
            }
        )*
    };
}
macro_rules! required {
    ($($n:ident),*) => {
        $(fn $n(&self) -> i64;)*
    };
}
macro_rules! provided {
    ($($n:ident by $m:ident),*) => {
        $(
            fn $n(&self) -> i64 {
                self.$m() * 2
            }
        )*
    };
}
macro_rules! assoc {
    ($t:ty, $k:expr) => {
        type Out = $t;
        const K: i64 = $k;
    };
}
macro_rules! assoc_decl {
    () => {
        type Out;
        const K: i64;
    };
}
macro_rules! nothing {
    () => {};
}
macro_rules! foreign {
    ($($n:ident($t:ty) -> $r:ty;)*) => {
        $(fn $n(x: $t) -> $r;)*
    };
}
macro_rules! delegate {
    ($tr:ident for $t:ident by $f:ident { $($n:ident)* }) => {
        impl $tr for $t {
            $(
                fn $n(&self) -> i64 {
                    self.$f.$n()
                }
            )*
            assoc! { u8, 7 }
        }
    };
}
extern "C" {
    foreign! {
        abs(i32) -> i32;
        llabs(i64) -> i64;
    }
    nothing!();
    fn strlen(s: *const u8) -> usize;
}
#[derive(Clone, Copy)]
struct P2 {
    x: i64,
    y: u8,
}
impl P2 {
    consts!(ZERO = 0, ONE = 1);
    nothing!();
    get_set! { x set_x: i64, y set_y: u8 }
    methods! {
        /// Doc.
        #[inline]
        pub fn sum(&self, k: i64) -> i64 { self.x + self.y as i64 + k }
        fn take(self) -> i64 { self.x * 2 }
        fn make(x: i64) -> P2 { P2 { x, y: Self::ONE as u8 } }
    }
    fn last(&self) -> i64 {
        self.sum(Self::ONE)
    }
}
trait Shape {
    assoc_decl!();
    required!(area, edge);
    provided!(double_area by area, double_edge by edge);
    nothing! {}
    fn all(&self) -> i64 {
        self.double_area() * 1000 + self.double_edge()
    }
}
struct Outer {
    inner: P2,
}
impl Shape for P2 {
    assoc!(i64, 5);
    fn area(&self) -> i64 {
        self.x * self.y as i64
    }
    fn edge(&self) -> i64 {
        self.x + self.y as i64
    }
}
delegate!(Shape for Outer by inner { area edge });
fn k<T: Shape>(t: &T) -> i64 {
    T::K * 10000 + t.all()
}
fn main() {
    let mut q = P2::make(5);
    p(q.set_x(6).set_y(7).sum(P2::ZERO));
    p(q.x() * q.y() as i64);
    p(q.last());
    p(q.take());
    p(k(&q));
    p(k(&Outer { inner: q }));
    let o: <Outer as Shape>::Out = 255;
    p(o as i64);
    nl();
    unsafe {
        p(abs(-5) as i64);
        p(llabs(-6));
        p(strlen(b"abc\0".as_ptr()) as i64);
    }
    nl();
}
