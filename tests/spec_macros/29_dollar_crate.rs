// `$crate` is the crate root wherever the macro is used, and also works in macros it calls, types, patterns, `use` and
// generic arguments.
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

mod lib {
    pub struct Counter {
        pub n: i64,
    }
    impl Counter {
        pub const STEP: i64 = 3;
        pub fn new() -> Counter {
            Counter { n: 0 }
        }
        pub fn add(&mut self, k: i64) -> i64 {
            self.n += k;
            self.n
        }
    }
    pub trait Double {
        fn double(&self) -> i64;
    }
    impl Double for i64 {
        fn double(&self) -> i64 {
            *self * 2
        }
    }
    pub fn helper(x: i64) -> i64 {
        x + 1
    }
    pub mod kinds {
        pub enum Kind {
            Low,
            High(i64),
        }
    }
    pub fn id<T>(t: T) -> T {
        t
    }
}
#[macro_export]
macro_rules! count {
    ($($e:expr),*) => {{
        let mut c = $crate::lib::Counter::new();
        $(c.add($crate::lib::helper($e));)*
        c.add($crate::lib::Counter::STEP)
    }};
}
#[macro_export]
macro_rules! nested {
    ($e:expr) => {
        $crate::count!($e, $crate::count!($e))
    };
}
macro_rules! classify {
    ($e:expr) => {
        match $e {
            $crate::lib::kinds::Kind::Low => 0,
            $crate::lib::kinds::Kind::High(n) => n,
        }
    };
}
macro_rules! typed {
    ($n:ident, $e:expr) => {
        let $n: ($crate::lib::Counter, i64) = ($crate::lib::Counter { n: $e }, <$crate::lib::Counter>::STEP);
    };
}
macro_rules! import {
    ($n:ident) => {
        use $crate::lib::{helper as $n, Double};
        #[allow(unused_imports)]
        use $crate::lib::kinds::*;
    };
}
macro_rules! implement {
    ($t:ty) => {
        impl $crate::lib::Double for $t {
            fn double(&self) -> i64 {
                $crate::lib::Double::double(&(*self as i64)) + 1
            }
        }
    };
}
mod user {
    // Not the names meant by the macros.
    mod lib {
        pub fn helper(_: i64) -> i64 {
            -1000
        }
    }
    import!(plus);
    implement!(u8);
    pub fn run() -> i64 {
        count!(1, 2) * 1000 + plus(4) + lib::helper(0)
    }
    pub fn doubled() -> i64 {
        5i64.double() * 100 + 5u8.double()
    }
    pub fn kinds() -> i64 {
        classify!(Kind::High(8)) + classify!(Kind::Low)
    }
    pub fn id() -> i64 {
        crate::generic!(7)
    }
}
#[macro_export]
macro_rules! generic {
    ($e:expr) => {
        $crate::lib::id::<$crate::Num>($e)
    };
}
type Num = i64;
fn main() {
    p(user::run());
    p(user::doubled());
    p(user::kinds());
    p(user::id());
    p(nested!(10));
    typed!(q, 4);
    p(q.0.n * q.1);
    nl();
}
