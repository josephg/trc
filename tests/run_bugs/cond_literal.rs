// The operand of `return` and `break` in a condition is an expression of its own, with struct literals. Values of `T: Copy` need no drop in a `const fn`.
#![allow(warnings)]
struct P { a: i32 }
fn ret(b: bool) -> P { if b || return P { a: 1 } { } P { a: 2 } }
fn brk(b: bool) -> i32 { let p = loop { if b || break P { a: 3 } { return 4; } }; p.a }
fn lab(b: bool) -> i32 { let p = 'x: { while b || break 'x P { a: 5 } { return 6; } P { a: 7 } }; p.a }
fn mat(b: bool) -> P { match b || return P { a: 8 } { true => P { a: 9 }, false => P { a: 10 } } }
macro_rules! m { ($b:expr) => { if $b || return P { a: 11 } { } } }
fn mac(b: bool) -> P { m!(b); P { a: 12 } }
struct Z<T>(T, i32);
const fn cg<T: Copy>(w: Z<T>) -> i32 { w.1 }
const fn co<T: Copy>(w: Option<T>, u: (T, [T; 2])) -> bool { w.is_some() }
const N: i32 = cg(Z(1u8, 13));
fn main() {
    println!("{} {} {} {}", ret(true).a, ret(false).a, brk(true), brk(false));
    println!("{} {} {} {}", lab(true), lab(false), mat(true).a, mat(false).a);
    println!("{} {} {N} {}", mac(true).a, mac(false).a, co(Some(1), (1, [1, 1])));
}
