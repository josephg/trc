// `#[macro_use]` lets the macros of a module go on after it, also through several modules and from inside macros.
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

#[macro_use]
mod m1 {
    macro_rules! one {
        () => {
            1
        };
    }
    #[macro_use]
    pub mod deeper {
        macro_rules! two {
            () => {
                one!() + 1
            };
        }
        macro_rules! one_again {
            () => {
                one!()
            };
        }
    }
    pub mod closed {
        #[allow(unused_macros)]
        macro_rules! one {
            () => {
                100
            };
        }
        pub fn get() -> i64 {
            one!()
        }
    }
    pub fn get() -> i64 {
        two!() * 10 + one!()
    }
}
fn before() -> i64 {
    one!()
}
#[macro_use]
mod m2 {
    macro_rules! three {
        () => {
            3
        };
    }
    macro_rules! one {
        () => {
            11
        };
    }
}
macro_rules! module {
    ($n:ident: $($m:ident = $e:expr),*) => {
        #[macro_use]
        mod $n {
            $(
                macro_rules! $m {
                    () => {
                        $e
                    };
                }
            )*
            pub fn sum() -> i64 {
                0 $(+ $m!())*
            }
        }
    };
}
module!(made: four = 4, five = 2 + 3);
fn main() {
    p(before());
    p(m1::get());
    p(m1::closed::get());
    p(two!());
    p(three!());
    p(one!());
    p(one_again!());
    p(four!() * five!());
    p(made::sum());
    nl();
}
