// The bounds of an impl: for its methods and constants, and in the heads of impls and types.
#![allow(unused, dead_code)]
use std::collections::HashMap;

trait Tr {
    const C: i32 = 1;
}
impl Tr for u16 {}

struct G<T>(T);
impl<T: Tr> G<T> {
    const ONE: i32 = 1;
    const OF_T: i32 = T::C;
    fn made() -> u8 {
        1
    }
    fn get(&self) -> u8 {
        1
    }
}

fn of_param<T>(x: G<T>) -> i32 {
    x.get();
    G::<T>::made();
    G::<T>::ONE
}
fn of_type(x: G<u8>, y: &G<u16>) -> [i32; 3] {
    x.get();
    y.get();
    G::<u8>::made();
    let ok = G::<u16>::ONE;
    [G::<u8>::ONE, G::<u8>::OF_T, G::<u16>::OF_T]
}

struct Plain(u8);
#[derive(Clone)]
struct Derived<T>(T);
trait Go {
    fn go(&self) {}
}
impl<T: Copy> Go for Vec<T> {}
impl<T: Copy> Go for Derived<T> {}

fn of_core(mut a: Vec<Plain>, b: Option<Plain>, c: Box<Plain>, d: [Plain; 2]) {
    a.dedup();
    a.clone();
    b.clone();
    c.clone();
    d.clone();
    a.go();
}
fn derived(a: Derived<Plain>, b: &Derived<Plain>) {
    a.clone();
    a.go();
    b.go();
    let c: Derived<Plain> = Derived(Plain(1));
}
fn map(m: &mut HashMap<Plain, u8>, k: Plain) {
    m.get(&k);
    m.keys();
    m.contains_key(&k);
    m.insert(k, 1);
}

fn main() {}
