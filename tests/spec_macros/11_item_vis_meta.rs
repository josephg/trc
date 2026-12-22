// `item`, `vis` (also empty) and `meta` arguments.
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

macro_rules! items {
    ($($i:item)*) => {
        $($i)*
    };
}
macro_rules! in_module {
    ($m:ident, $($i:item)*) => {
        pub mod $m {
            $($i)*
        }
    };
}
macro_rules! constant {
    ($($v:vis $n:ident = $e:expr;)*) => {
        $($v const $n: i64 = $e;)*
    };
}
macro_rules! strukt {
    ($(#[$m:meta])* $v:vis struct $n:ident { $($(#[$fm:meta])* $fv:vis $f:ident: $t:ty),* $(,)? }) => {
        $(#[$m])*
        $v struct $n {
            $($(#[$fm])* $fv $f: $t),*
        }
        impl $n {
            $v fn total(&self) -> i64 {
                0 $(+ self.$f as i64)*
            }
        }
    };
}
macro_rules! tuple {
    ($n:ident($($v:vis $t:ty),*)) => {
        pub struct $n($($v $t),*);
    };
}
macro_rules! has_vis {
    ($v:vis,) => { stringify!($v).len() as i64 };
}
macro_rules! attributes {
    ($(#[$m:meta])*; $i:item) => {
        $(#[$m])*
        #[allow(unused)]
        $i
    };
}
items! {
    fn one() -> i64 { 1 }
    pub struct Unit;
    #[derive(Clone, Copy)]
    pub enum E { A, B }
    impl E {
        fn n(self) -> i64 { match self { E::A => 5, E::B => 6 } }
    }
    pub(crate) const TWO: i64 = 2;
    mod inner { pub static THREE: i64 = 3; }
    use inner::THREE;
    trait Named { fn name(&self) -> i64; }
    impl Named for Unit { fn name(&self) -> i64 { 4 } }
    type Num = i64;
}
in_module!(wrapped, pub fn seven() -> i64 { hidden() } fn hidden() -> i64 { 7 });
mod scope {
    constant! {
        pub A = 10;
        pub(crate) B = 11;
        C = 12;
        pub(super) D = A + B + C;
    }
    strukt! {
        /// Doc comments are attributes.
        #[derive(Clone, Copy)]
        #[allow(dead_code)]
        pub struct Mixed {
            pub a: u8,
            /** The second. */
            #[doc = "field"]
            pub(crate) b: i64,
            pub c: bool,
        }
    }
    tuple!(T3(pub i64, pub(crate) u8, i64));
    impl T3 {
        pub fn new() -> T3 {
            T3(1, 2, 3)
        }
        pub fn last(&self) -> i64 {
            self.2
        }
    }
}
attributes! {
    /// Something.
    #[inline]
    #[must_use];
    fn attributed() -> i64 { 20 }
}
fn main() {
    let n: Num = one() + TWO * THREE;
    p(n);
    p(Unit.name());
    p(E::A.n() * E::B.n());
    p(wrapped::seven());
    p(attributed());
    nl();
    p(scope::A);
    p(scope::B);
    p(scope::D);
    let m = scope::Mixed { a: 1, b: 2, c: true };
    let k = m;
    p(m.total() + k.b);
    let t = scope::T3::new();
    p(t.0 + t.1 as i64 + t.last());
    p((has_vis!(,) == 0) as i64);
    p((has_vis!(pub,) > 0) as i64);
    p((has_vis!(pub(crate),) > has_vis!(pub,)) as i64);
    nl();
}
