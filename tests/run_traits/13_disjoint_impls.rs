// Impls that rustc can tell apart: by bounds on types of this crate and by references to known types.

extern "C" {
    fn putchar(c: i32) -> i32;
}
fn num(n: u64) {
    if n >= 10 {
        num(n / 10);
    }
    unsafe {
        putchar(48 + (n % 10) as i32);
    }
}
fn line(n: u64) {
    num(n);
    unsafe {
        putchar(10);
    }
}

trait N {}
impl N for u8 {}
trait K {
    fn k(&self) -> u64;
}
impl<T: N> K for T {
    fn k(&self) -> u64 {
        1
    }
}
struct S;
struct W<T>(T);
impl K for S {
    fn k(&self) -> u64 {
        2
    }
}
impl K for &S {
    fn k(&self) -> u64 {
        3
    }
}
impl K for &bool {
    fn k(&self) -> u64 {
        4
    }
}
impl<T> K for W<T> {
    fn k(&self) -> u64 {
        5
    }
}
impl<T> K for [T; 2] {
    fn k(&self) -> u64 {
        6
    }
}
trait C {
    fn c(&self) -> u64;
}
impl<T: Copy> C for T {
    fn c(&self) -> u64 {
        7
    }
}
impl C for S {
    fn c(&self) -> u64 {
        8
    }
}
impl<T> C for W<T> {
    fn c(&self) -> u64 {
        9
    }
}
fn k<T: K>(t: T) -> u64 {
    t.k()
}
fn c<T: C>(t: T) -> u64 {
    t.c()
}
fn main() {
    line(k(1u8));
    line(k(S));
    line(k(&S));
    line(k(&true));
    line(k(W('c')));
    line(k([S, S]));
    line(c(1) + c(&S) + c("x"));
    line(c(S));
    line(c(W(1)));
}
