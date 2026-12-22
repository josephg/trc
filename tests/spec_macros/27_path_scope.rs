// Path scope: `#[macro_export]` puts a macro in the crate root, `use` makes others importable, also before their
// definition and under other names.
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

mod early {
    // The macros are defined further down.
    use crate::tools::half;
    use crate::tools::inner::{deep, deep as deeper};
    pub fn run() -> i64 {
        crate::exported!(1) + half!(10) + deep!() + deeper!()
    }
}
mod tools {
    macro_rules! half {
        ($e:expr) => {
            $e / 2
        };
    }
    pub(crate) use half;
    pub mod inner {
        #[macro_export]
        macro_rules! exported {
            ($e:expr) => {
                $e + 100
            };
        }
        macro_rules! deep_ {
            () => {
                1000
            };
        }
        pub(crate) use deep_ as deep;
        pub fn textual() -> i64 {
            deep_!() + half!(4)
        }
    }
    macro_rules! private {
        () => {
            3
        };
    }
    pub fn private() -> i64 {
        private!()
    }
    pub(super) use private as public;
}
mod names {
    // One name for a macro, a type and a fn.
    macro_rules! thing_ {
        () => {
            1
        };
    }
    pub(crate) use thing_ as thing;
    #[allow(non_camel_case_types)]
    pub struct other_thing;
    pub fn thing() -> i64 {
        2
    }
}
mod glob {
    use crate::names::*;
    pub fn run() -> i64 {
        thing!() * 10 + thing()
    }
}
use names::thing;
fn main() {
    p(early::run());
    p(tools::half!(9));
    p(tools::inner::textual());
    p(crate::tools::inner::deep!());
    p(self::tools::public!() + tools::private());
    p(exported!(5));
    p(crate::exported! { 6 });
    nl();
    p(thing!() * 10 + thing());
    p(glob::run());
    {
        // Textual scope comes before path scope.
        macro_rules! thing {
            () => {
                7
            };
        }
        p(thing!());
        p(names::thing!());
    }
    p(thing!());
    nl();
}
