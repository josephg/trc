// Macros that define macros: without parameters, with ones from outside, with their own `$` passed in, and two levels.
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

macro_rules! constant_macro {
    ($n:ident, $e:expr) => {
        macro_rules! $n {
            () => { $e };
        }
    };
}
// `$x` is not known here, so it stays for the inner macro.
macro_rules! unary {
    ($n:ident, $op:tt $k:literal) => {
        macro_rules! $n {
            ($x:expr) => { $x $op $k };
        }
    };
}
// Repetitions of the inner macro need a `$` that is an argument of the outer one.
macro_rules! variadic {
    ($d:tt $n:ident $start:literal $op:tt) => {
        macro_rules! $n {
            ($d($d e:expr),*) => { $start $d($op $d e)* };
        }
    };
}
macro_rules! level1 {
    ($d:tt $a:ident $b:ident) => {
        macro_rules! $a {
            ($d c:ident $d e:tt) => {
                macro_rules! $b {
                    ($d e($d e t:tt)*) => { [$d c, $d e($d e t)*] };
                }
            };
        }
    };
}
macro_rules! names {
    ($($n:ident = $v:literal),*) => {
        macro_rules! lookup {
            $(($n) => { $v };)*
            ($other:ident) => { -1 };
        }
        macro_rules! all_names {
            ($m:ident) => { $m!($($n),*) };
        }
    };
}
macro_rules! count {
    ($($t:ident),*) => { 0 $(+ lookup!($t))* };
}
constant_macro!(ten, 5 + 5);
unary!(plus3, + 3);
unary!(shl2, << 2);
variadic!($ sum 0 +);
variadic!($ product 1 *);
level1!($ make_pair_with pair);
names!(red = 1, green = 2, blue = 4);
fn eleven() -> i64 {
    constant_macro!(eleven, ten!() + 1);
    eleven!()
}
fn main() {
    p(ten!() * 2);
    p(eleven());
    p(plus3!(4) * 2);
    p(shl2!(1 + 1));
    p(sum!(1, 2, 3) * 10);
    p(product!(2, 3, 4 + 1));
    p(sum!() + product!());
    nl();
    let first = 7;
    make_pair_with!(first $);
    let q = pair!(3 * 3);
    p(q[0] * 10 + q[1]);
    p(lookup!(blue) * 10 + lookup!(green));
    p(lookup!(black));
    p(all_names!(count));
    nl();
}
