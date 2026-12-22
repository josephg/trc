// Textual scope: from the definition to the end of the block or module, into modules below it, not after them; a later
// definition replaces an earlier one from there on.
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

macro_rules! v {
    () => {
        1
    };
}
fn first() -> i64 {
    v!()
}
mod a {
    pub fn before() -> i64 {
        v!()
    }
    macro_rules! v {
        () => {
            2
        };
    }
    pub fn after() -> i64 {
        v!()
    }
    pub mod b {
        pub fn inherited() -> i64 {
            v!() + 10
        }
        macro_rules! v {
            () => {
                3
            };
        }
        pub fn own() -> i64 {
            v!()
        }
    }
    pub fn after_b() -> i64 {
        v!()
    }
}
fn second() -> i64 {
    v!()
}
macro_rules! v {
    () => {
        4
    };
}
fn third() -> i64 {
    v!()
}
// The names in a body are looked up where the macro is used.
macro_rules! via {
    () => {
        v!()
    };
}
macro_rules! v {
    () => {
        5
    };
}
fn fourth() -> i64 {
    via!()
}
fn main() {
    p(first());
    p(a::before());
    p(a::after());
    p(a::b::inherited());
    p(a::b::own());
    p(a::after_b());
    p(second());
    p(third());
    p(fourth());
    nl();
    p(v!());
    macro_rules! v {
        () => {
            6
        };
    }
    p(v!());
    {
        p(v!());
        macro_rules! v {
            () => {
                7
            };
        }
        p(v!());
        p(via!());
    }
    p(v!());
    let f = || {
        macro_rules! v {
            ($x:expr) => {
                $x + 8
            };
        }
        v!(1)
    };
    p(f());
    if v!() == 6 {
        macro_rules! v {
            () => {
                10
            };
        }
        p(v!());
    }
    for i in 0..2 {
        p(v!() + i);
        macro_rules! v {
            () => {
                11
            };
        }
        p(v!() + i);
    }
    p(match v!() {
        6 => {
            macro_rules! v {
                () => {
                    12
                };
            }
            v!()
        }
        _ => v!(),
    });
    nl();
}
