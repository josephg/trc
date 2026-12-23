#![feature(decl_macro)]
use std::cell::Cell;
struct W(&'static str, u32);
macro weak { (fn $name:ident($($p:ident : $t:ty),*) -> $r:ty;) => {
    static DLSYM: W = { const N: &str = stringify!($name); W(N, N.len() as u32) };
    let $name = &DLSYM;
} }
macro both($a:ident, $e:expr) { struct S(u32); impl S { fn get(&self) -> u32 { self.0 + K } } const K: u32 = 10; fn $a() -> u32 { S($e).get() } fn help() -> u32 { $a() * 2 } let $a = help(); }
macro_rules! rules { ($n:ident) => { static ST: u32 = 5; let $n = ST; both!(inner, 4); let $n = $n + inner; }; }
macro nest($n:ident) { static Q: u32 = 3; weak!(fn $n() -> u8;); static P: u32 = Q; let $n = $n.1 + P; }
macro en($v:ident) { enum E { A, B(u8) } use E::*; let $v = match if $v > 1 { B(2) } else { A } { A => 0, B(x) => x }; }
fn gen<T: Copy + Into<u64>>(t: T) -> u64 { macro add($e:expr) {{ fn id<U>(u: U) -> U { u } let _ = id(1); id($e) }} let a = { add!(t.into()) }; let b = { add!(a + 1) }; a + b }
fn main() {
    weak!(fn getentropy(b: u8) -> i32;);
    weak!(fn other() -> i32;);
    println!("{} {} {} {}", getentropy.0, getentropy.1, other.0, other.1);
    const K: u32 = 1;
    both!(f, K);
    both!(h, K + 1);
    println!("{f} {h} {K}");
    rules!(z); println!("{z} {ST}");
    nest!(m); nest!(m2); println!("{m} {m2}");
    let v = 2u8; en!(v); let w = 0u8; en!(w); println!("{v} {w}");
    println!("{}", gen(5u8) + gen(7u32));
    let c = Cell::new(0); for _ in 0..3 { weak!(fn looped() -> u8;); c.set(c.get() + looped.1); } println!("{}", c.get());
    let l = || { weak!(fn clo() -> u8;); clo.0 }; println!("{}", l());
}
