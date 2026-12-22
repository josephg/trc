// What an argument is after it was matched once: `expr`, `ty`, `pat` and the like are one opaque piece for the next
// macro, `ident`, `lifetime` and `tt` stay tokens.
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

macro_rules! what {
    (x) => { 1 };
    (5) => { 2 };
    ($a:ident + $b:ident) => { 3 };
    (u8) => { 4 };
    ({ $($t:tt)* }) => { 5 };
    ('a) => { 6 };
    ($e:expr) => { 7 };
}
macro_rules! as_expr { ($e:expr) => { what!($e) }; }
macro_rules! as_ident { ($e:ident) => { what!($e) }; }
macro_rules! as_tt { ($($e:tt)*) => { what!($($e)*) }; }
macro_rules! as_lifetime { ($e:lifetime) => { what!($e) }; }
macro_rules! as_block { ($e:block) => { what!($e) }; }
macro_rules! as_literal { ($e:literal) => { what!($e) }; }
macro_rules! group {
    ($($t:tt)*) => { groups!([$($t)*]) };
}
macro_rules! groups {
    ([$a:tt]) => { 1 };
    ([$a:tt $b:tt]) => { 2 };
    ([$($a:tt)*]) => { 3 };
}
macro_rules! expr_then { ($e:expr) => { group!($e) }; }
macro_rules! two_then { ($e:expr, $f:expr) => { group!($e $f) }; }
// An `expr` can go on as `expr`, a `ty` as `ty`, a `pat` as `pat`; operands stay one.
macro_rules! double { ($e:expr) => { $e * 2 }; }
macro_rules! pass1 { ($e:expr) => { double!($e) }; }
macro_rules! pass2 { ($e:expr) => { pass1!($e) + pass1!($e + 1) }; }
macro_rules! size { ($t:ty) => { core::mem::size_of::<$t>() as i64 }; }
macro_rules! size2 { ($t:ty) => { size!($t) + size!(($t, $t)) + size!([$t; 2]) }; }
macro_rules! is { ($e:expr, $p:pat) => { match $e { $p => 1, _ => 0 } }; }
macro_rules! is2 { ($e:expr, $p:pat) => { is!($e, $p) + is!(($e, $e), ($p, 3)) }; }
macro_rules! run { ($b:block) => { run2!($b) }; }
macro_rules! run2 { ($b:block) => { $b + 1 }; }
macro_rules! paths { ($p:path) => { paths2!($p) }; }
macro_rules! paths2 { ($p:path) => { $p(20) }; }
macro_rules! item { ($i:item) => { item2!($i); }; }
macro_rules! item2 { ($i:item) => { $i }; }
// An `ident` can still become a part of anything.
macro_rules! ident { ($i:ident) => { ident2!($i + 1) }; }
macro_rules! ident2 { ($i:ident + $e:expr) => { $i($e) }; }
item!(fn made(x: i64) -> i64 { x + 1 });
fn main() {
    let x = 5;
    p(what!(x));
    p(what!(x + x));
    p(what!(x + 5));
    p(what!({ 1 }));
    nl();
    p(as_expr!(x));
    p(as_expr!(5));
    p(as_expr!(x + x));
    p(as_expr!({ 1 }));
    p(as_ident!(x));
    p(as_ident!(u8));
    p(as_tt!(x));
    p(as_tt!(5));
    p(as_tt!(x + x));
    p(as_tt!({ 1 }));
    p(as_tt!('a));
    p(as_lifetime!('a));
    p(as_block!({ 1 }));
    p(as_literal!(5));
    nl();
    p(group!(a + b));
    p(expr_then!(x + x));
    p(two_then!(x + x, 1));
    nl();
    p(pass2!(x + 1));
    p(size2!(u16));
    p(is2!(3, 1 | 3));
    p(is2!(4, 1 | 3));
    p(run!({ 7 }));
    p(paths!(made));
    p(ident!(made));
    nl();
}
