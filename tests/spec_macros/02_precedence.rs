// An `expr` argument is one operand, whatever surrounds it; tokens passed as `tt` are not.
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

macro_rules! mul {
    ($a:expr, $b:expr) => {
        $a * $b
    };
}
macro_rules! mul_tt {
    ($($t:tt)*) => {
        2 * $($t)* * 2
    };
}
macro_rules! sub {
    ($a:expr, $b:expr) => {
        $a - $b
    };
}
macro_rules! neg {
    ($a:expr) => {
        -$a
    };
}
macro_rules! not {
    ($a:expr) => {
        !$a
    };
}
macro_rules! cast {
    ($a:expr, $t:ty) => {
        $a as $t
    };
}
macro_rules! cmp {
    ($a:expr, $b:expr) => {
        $a == $b
    };
}
macro_rules! both {
    ($a:expr, $b:expr) => {
        $a && $b
    };
}
macro_rules! call {
    ($a:expr) => {
        $a.wrapping_add(1)
    };
}
macro_rules! plus {
    () => {
        1 + 2
    };
}
macro_rules! index {
    ($a:expr, $i:expr) => {
        $a[$i]
    };
}
macro_rules! deref {
    ($a:expr) => {
        *$a
    };
}
fn b(x: bool) {
    p(x as i64);
}
struct S {
    v: [i64; 4],
}
fn main() {
    p(mul!(1 + 2, 3 + 4));
    p(mul_tt!(1 + 2));
    p(sub!(10, 5 - 3));
    p(sub!(sub!(10, 5), sub!(4, 1)));
    p(mul!(mul!(1 + 1, 2 + 1), 4 - 1) - sub!(1, 2));
    nl();
    p(neg!(3 - 5));
    p(neg!(neg!(3)));
    p(neg!(2i64) + 1);
    b(not!(1 < 2));
    b(not!(false || true) || not!(true && false));
    p(not!(5i64 & 4));
    nl();
    // `as` applies to the whole argument, and a macro call is an operand too.
    p(cast!(200i64 + 100, u8) as i64);
    p(cast!(-1i64, u8) as i64);
    p(200i64 + cast!(100i64, u8) as i64);
    p(cast!(2 + 3i64, i64) * 2);
    b(cmp!(1 + 1, 2));
    b(cmp!((1 < 2), !(3 > 2)));
    b(cmp!(cmp!(1, 2), cmp!(3, 4)));
    b(both!(true || false, false || true));
    b(both!(false, true) || true);
    nl();
    // The result of a call is one operand as well.
    p(plus!() * 3);
    p(3 * plus!());
    p(-plus!());
    p(10 - plus!());
    p(plus!() as i64 * 2);
    p(call!(1i64 + 2));
    p(call!(-5i64));
    p(-call!(5i64));
    nl();
    let s = S { v: [1, 2, 3, 4] };
    let r = &s.v[2];
    p(index!(s.v, 1 + 2));
    p(index!([5, 6, 7], 1));
    p(deref!(r) * deref!(&s.v[1]));
    p(deref!(if s.v[0] == 1 { r } else { &s.v[0] }) + 1);
    p(mul!(if s.v[0] == 1 { 5 } else { 6 }, { 1 } + { 1 }));
    p(mul!(match s.v[1] { 2 => 3, _ => 4 }, 2));
    b(cmp!(s.v[0] << 1 | 1, 3));
    nl();
}
