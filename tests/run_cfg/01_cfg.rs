// `cfg` on everything that may carry it so far. What is cut out need not mean anything, but has to parse for rustc.
#![allow(unexpected_cfgs, dead_code, unused_variables, unused_mut, unused_assignments)]
extern "C" {
    fn putchar(c: i32) -> i32;
    #[cfg(any())]
    fn no_such_fn(x: NoSuchType) -> i32;
}
fn num(mut n: i64) {
    unsafe {
        if n < 0 { putchar('-' as i32); n = -n; }
        let mut d = 1;
        while n / d >= 10 { d = d * 10; }
        while d > 0 { putchar('0' as i32 + (n / d % 10) as i32); d = d / 10; }
        putchar(10);
    }
}
#[cfg(nope)] use nowhere::{A, B as C};
#[cfg(nope)] const X: [u8; { 3 }] = [1; { 3 }];
#[cfg(not(nope))] const X: i64 = 5;
#[cfg(nope)] pub(crate) const fn f() -> i64 { 1 }
#[cfg(all(not(nope), any(nope, not(any()))))] fn f() -> i64 { 2 }
#[cfg(nope)] mod gone { fn f() { missing() } }
#[cfg(nope)] mod no_file;
#[cfg(nope)] struct S<T>(T, Missing) where T: Copy;
#[cfg(nope)] struct S { a: Missing }
#[cfg_attr(not(nope), derive(Clone, Copy), allow(dead_code))]
#[cfg_attr(nope, no_such_attribute(1, 2), other)]
struct S {
    #[cfg(nope)] a: Map<Missing, Fn(i32) -> [u8; 4]>,
    b: i64,
    #[cfg(not(nope))] c: i64,
    #[cfg(nope)] d: i64
}
#[derive(Clone, Copy)]
enum E {
    #[cfg(nope)] Zero(Missing),
    One,
    #[cfg(nope)] Two = 1 << 7,
    #[cfg(not(nope))] Three,
    #[cfg(nope)] Four { a: Missing, b: i32 },
}
impl S {
    #[cfg(nope)] fn get(&self) -> Missing { missing }
    #[cfg(not(nope))] fn get(&self) -> i64 { self.b * 10 + self.c }
    #[cfg(nope)] const K: i64 = 1;
    #[cfg(not(nope))] const K: i64 = 7;
}
trait T { #[cfg(nope)] fn gone(&self) -> Missing; #[cfg(nope)] type A; fn t(&self) -> i64; #[cfg(nope)] const Q: Missing; }
#[cfg(nope)] impl T for Missing { fn t(&self) -> i64 { 0 } }
impl T for S { #[cfg(nope)] fn gone(&self) -> Missing { 1 } fn t(&self) -> i64 { self.b } }
macro_rules! pick { ($($i:item)*) => { $(#[cfg(nope)] $i)* } }
pick! { fn gone_by_macro() { missing() } }
macro_rules! both { ($a:expr, $b:expr) => { { #[cfg(nope)] { $a } #[cfg(not(nope))] { $b } } } }
fn tail() -> i64 {
    #[cfg(nope)] { return missing; }
    #[cfg(not(nope))] { 31 }
}
fn tail2() -> i64 {
    #[cfg(not(nope))] { 32 }
    #[cfg(nope)] { missing }
    #[cfg(nope)] missing()
}
fn body(e: E) -> i64 {
    #[cfg(nope)] let mut r: Missing = if a { 1 } else { missing };
    #[cfg(not(nope))] let mut r = 1;
    #[cfg(nope)] if missing { r = 100; } else if a { r = 1 } else { r = 200; }
    #[cfg(nope)] missing!{ a b c }
    #[cfg(nope)] missing!(a b c);
    #[cfg(not(nope))] { r += 1; }
    #[allow(unused_assignments)] let z = 4;
    #[cfg(nope)] match missing { A => 1, _ => 2 }.foo();
    match e {
        #[cfg(nope)] E::Zero(x) => missing::<A, B>(x),
        #[cfg(nope)] E::Two if missing => { 7 }
        E::One => r += 10,
        #[cfg(not(nope))] #[allow(dead_code)] E::Three => { r += 20 }
        #[cfg(nope)] _ => if a { 1 } else { 2 }
    }
    if cfg!(nope) { r += 1000 }
    if cfg!(all(unix, not(nope))) { r += 100 }
    #[cfg(nope)] return missing;
    r + z
}
fn main() {
    num(X); num(f());
    let s = S { b: 3, c: 4 };
    num(s.get()); num(S::K); num(s.t());
    num(E::One as i64); num(E::Three as i64);
    num(body(E::One)); num(body(E::Three)); num(tail()); num(tail2());
    num(both!(missing, 77));
}
