// Names in the body of a macro mean what was visible where the macro is defined: locals declared before it, also when
// shadowed at the call. Items are looked up at the call.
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

macro_rules! item_x {
    () => {
        value()
    };
}
fn value() -> i64 {
    1
}
mod other {
    pub fn value() -> i64 {
        2
    }
    pub fn get() -> i64 {
        item_x!() * 10
    }
}
static LIMIT: i64 = 50;
macro_rules! limit {
    () => {
        LIMIT + 1
    };
}
macro_rules! define_reader {
    ($n:ident, $v:ident) => {
        macro_rules! $n {
            () => {
                $v
            };
        }
    };
}
fn param(n: i64, f: &[i64]) -> i64 {
    macro_rules! at {
        ($i:expr) => {
            f[$i] * n
        };
    }
    let n = 1000;
    let f = 5;
    at!(0) + at!(1) + n + f
}
fn main() {
    p(item_x!());
    p(other::get());
    p(limit!());
    nl();
    let x = 1;
    macro_rules! read_x {
        () => {
            x
        };
    }
    p(read_x!());
    let x = 2;
    p(read_x!() * 10 + x);
    macro_rules! both {
        ($e:expr) => {
            read_x!() * 100 + x * 10 + $e
        };
    }
    let x = 3;
    p(both!(x));
    {
        let x = 4;
        p(both!(x));
        define_reader!(read_inner, x);
        let x = 5;
        p(read_inner!() * 10 + x);
    }
    nl();
    // Assignments reach the variable of the definition.
    let mut total = 0;
    macro_rules! add {
        ($($e:expr),*) => {
            $(total += $e;)*
        };
    }
    add!(1, 2);
    {
        let mut total = 100;
        add!(total, 4);
        total += 1;
        p(total);
    }
    add!();
    p(total);
    p(param(3, &[4, 5]));
    for k in 0..2 {
        macro_rules! show {
            () => {
                p(k)
            };
        }
        let k = 9;
        show!();
        p(k);
    }
    nl();
}
