// Statement position: a macro that expands to several statements, to items, to nothing, to an expression without `;`;
// `let`s with names of the caller stay visible.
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

macro_rules! lets {
    ($($v:ident)*, $e:expr) => {
        $(let $v = $e;)*
    };
}
macro_rules! last_without_semicolon {
    ($a:expr, $b:expr) => {
        p($a);
        p($b)
    };
}
macro_rules! nothing {
    ($($t:tt)*) => {};
}
macro_rules! unit {
    ($e:expr) => {
        p($e)
    };
}
macro_rules! value {
    ($e:expr) => {
        $e
    };
}
macro_rules! block_like {
    ($c:expr) => {
        if $c {
            p(1)
        } else {
            p(2)
        }
    };
}
macro_rules! statement_and_macro {
    ($($e:expr),*) => {
        $(unit!($e);)*
        nl();
        lets!(never_seen, 5);
        p(never_seen);
        nothing!(1);
        unit! { 9 }
    };
}
macro_rules! semicolons {
    () => {
        ;;
        p(3);;
        {}
        ;
    };
}
macro_rules! guard {
    ($c:expr, $($r:tt)*) => {
        if $c {
            return $($r)*;
        }
    };
}
fn sign(x: i64) -> i64 {
    guard!(x < 0, -1);
    guard!(x == 0, 0);
    1
}
// The tail of a block: the last expression of the expansion is the value.
fn tail(x: i64) -> i64 {
    unit!(x);
    value!(x + 1)
}
fn tail_braces(x: i64) -> i64 {
    unit! { x }
    value! { x + 2 }
}
fn tail_statements(x: i64) {
    // Without this `;` it would have to be an expression.
    last_without_semicolon!(x, x + 1);
}
fn main() {
    lets!(a b c, 7);
    p(a + b + c);
    lets! { a b, a * 2 }
    p(a + b);
    nl();
    last_without_semicolon!(1, 2);
    last_without_semicolon! { 3, 4 }
    nothing!();
    nothing! { let a = 1; }
    unit!(5);
    unit! { 6 };
    unit![7];
    value!(8);
    value!(p(8));
    nl();
    block_like!(a > 0);
    block_like! { a < 0 }
    { block_like!(true) }
    semicolons!();
    nl();
    statement_and_macro!(a, b);
    nl();
    p(sign(-3) * 100 + sign(0) * 10 + sign(3));
    p(tail(1));
    p(tail_braces(1));
    tail_statements(5);
    let r = {
        lets!(q, 3);
        q * value!(q)
    };
    p(r);
    if a > 1 {
        last_without_semicolon!(1, 1);
    }
    for i in 0..2 {
        unit!(i)
    }
    let x = value! { 4 } + 1;
    p(x);
    p(match x { 5 => value!(6), _ => { value! { 7 } } });
    nl();
}
