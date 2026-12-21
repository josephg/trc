// Modules, paths, use (groups, globs, renames, re-exports), order independence, split impls.
extern "C" {
    fn putchar(c: i32) -> i32;
}

fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn print_u64(n: u64) {
    if n >= 10 {
        print_u64(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn print_i64(n: i64) {
    if n < 0 {
        put(b'-');
        print_u64((n as u64).wrapping_neg());
    } else {
        print_u64(n as u64);
    }
}
// Prints `n` and a separating space.
fn p(n: i64) {
    print_i64(n);
    put(b' ');
}
fn nl() {
    put(b'\n');
}
fn main() {
    // Everything used here is declared later in the file.
    p(geometry::shapes::unit().area());
    p(renamed(4));
    p(alpha() + beta::beta());
    p(deep());
    p(facade::hidden());
    p(shadow::which());
    p(Square::DOUBLE);
    let q: Alias = Square { side: 6 };
    p(q.area());
    p(q.perimeter());
    p(geometry::namespaces());
    p(crate::geometry::shapes::inner::relative());
    nl();
}

use facade::renamed_fn as renamed;
use geometry::shapes::{self as sh, Square};
use nest::{
    beta::{self},
    *,
};
type Alias = sh::Square;

mod geometry {
    pub mod shapes {
        pub struct Square {
            pub side: i64,
        }
        pub fn unit() -> Square {
            Square { side: super::SIDE }
        }
        pub mod inner {
            use super::super::SIDE;
            pub fn relative() -> i64 {
                let a = self::local() + super::unit().side;
                a * SIDE + crate::nest::alpha()
            }
            fn local() -> i64 {
                100
            }
        }
    }
    const SIDE: i64 = 2;

    // Types and values live in different namespaces.
    pub struct Both {
        pub v: i64,
    }
    #[allow(non_snake_case)]
    fn Both() -> i64 {
        8
    }
    pub fn namespaces() -> i64 {
        let b = Both { v: 1 };
        b.v + Both()
    }
}

// Inherent impls may live in any module and be split.
mod impls {
    use crate::geometry::shapes::Square;
    impl Square {
        pub const DOUBLE: i64 = 2 * Self::BASE;
        const BASE: i64 = 21;
        pub fn area(&self) -> i64 {
            self.side * self.side
        }
    }
}
impl Square {
    fn perimeter(&self) -> i64 {
        self.side * 4
    }
}

mod nest {
    pub fn alpha() -> i64 {
        1000
    }
    pub mod beta {
        pub fn beta() -> i64 {
            super::alpha() * 2
        }
        pub mod gamma {
            pub(crate) fn deep() -> i64 {
                super::super::alpha() + super::beta()
            }
        }
    }
    pub(crate) use self::beta::gamma::deep;
}

mod facade {
    pub use self::private::*;
    mod private {
        pub fn hidden() -> i64 {
            31337
        }
        pub fn renamed_fn(x: i64) -> i64 {
            x * 11
        }
    }
}

mod shadow {
    mod g {
        pub fn f() -> i64 {
            1
        }
    }
    use g::*;
    // An explicit item shadows a glob import.
    fn f() -> i64 {
        2
    }
    pub fn which() -> i64 {
        f() * 10 + g::f()
    }
}
