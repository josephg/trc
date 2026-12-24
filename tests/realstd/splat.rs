// `#[rustc_splat]`: a parameter that takes all the arguments that the others leave, as a tuple.
#![feature(splat, tuple_trait, cmp_splat)]
#![allow(incomplete_features)]
use std::marker::Tuple;
fn two(#[rustc_splat] (a, b): (u32, i8)) -> i64 { a as i64 - b as i64 }
fn mid(x: u8, #[rustc_splat] t: (String, u64), y: f64) -> String { format!("{x} {} {} {y}", t.0, t.1) }
fn none(x: i32, #[rustc_splat] _t: ()) -> i32 { x }
fn count<T: Tuple + std::fmt::Debug>(#[rustc_splat] t: T) -> String { format!("{t:?}") }
struct Loud(i32);
impl Drop for Loud { fn drop(&mut self) { println!("drop {}", self.0); } }
struct S(i32);
trait Args: Tuple { fn on(self, s: &S) -> i32; }
impl Args for () { fn on(self, s: &S) -> i32 { s.0 } }
impl Args for (i32,) { fn on(self, s: &S) -> i32 { s.0 + self.0 } }
impl Args for (i32, String) { fn on(self, s: &S) -> i32 { s.0 + self.0 + self.1.len() as i32 } }
impl S {
    fn m<A: Args>(&self, #[rustc_splat] a: A) -> i32 { a.on(self) }
    fn clo<T>(&self, #[rustc_splat] t: (T, fn(T) -> i32)) -> i32 { (t.1)(t.0) }
}
trait Tr { fn f(&self, n: u8, #[rustc_splat] t: (u8, &str)) -> String; }
impl Tr for S { fn f(&self, n: u8, #[rustc_splat] (a, b): (u8, &str)) -> String { format!("{}{n}{a}{b}", self.0) } }
fn main() {
    println!("{} {}", two(5, 7), two(5, 7,));
    println!("{}", mid(1, "a".to_string(), 2, 3.5));
    println!("{} {}", none(4), none(4,));
    println!("{} {} {}", count(), count(1), count(1, "x", (2.5, 'c')));
    let s = S(10);
    println!("{} {} {} {}", s.m(), s.m(5), s.m(5, "abc".to_owned()), S::m(&s, 7));
    println!("{}", s.clo(20u8, |x| x as i32 + 1));
    println!("{} {}", s.f(1, 2, "z"), (&s as &dyn Tr).f(3, 4, "y"));
    fn take(#[rustc_splat] t: (Loud, i32, Loud)) { println!("in {}", t.1); }
    take(Loud(1), { println!("arg"); 2 }, Loud(3));
    let r: Result<(), i32> = (|| { take(Loud(4), Err(5)?, Loud(6)); Ok(()) })(); println!("{r:?}");
    println!("{} {} {:?}", std::cmp::smallest(3, 1, 2), std::cmp::largest(3, 5), std::cmp::largest("b", "a", "c", "bb"));
}
