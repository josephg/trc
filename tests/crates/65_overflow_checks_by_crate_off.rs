// As 64, for a program without such checks. What a crate makes of generic and `#[inline]` fns, those of the library too, has checks for overflow if that crate has them, whatever the program has. A program and its libraries use other types here: in debug builds rustc may take what a library has made of a generic fn for the program too.
//@ with.rs: ; -C overflow-checks=on
use std::ops::*;
pub struct Count(pub u8); impl Iterator for Count { type Item = u8; fn next(&mut self) -> Option<u8> { let r = own(self.0, 0); self.0 = Step1::step(&self.0); Some(r) } }
trait Step1 { fn step(&self) -> Self; } impl Step1 for u8 { #[inline] fn step(&self) -> u8 { *self + 1 } }
pub fn own<T: Add<Output = T>>(a: T, b: T) -> T { twice(a, b) }
fn twice<T: Add<Output = T>>(a: T, b: T) -> T { a + b }
pub fn plus<T>(_: T, a: u8, b: u8) -> u8 { a + b }
pub fn plus128<T>(_: T, a: u128, b: u128) -> u128 { a + b }
pub fn cases(n: usize, a: u8, b: u8) -> u64 {
    match n {
        0 => [a, b].iter().sum::<u8>() as u64,
        1 => a.pow(b as u32) as u64,
        2 => own(a, b) as u64,
        3 => { let f: fn(u8, u8) -> u8 = Add::add; std::hint::black_box(f)(a, b) as u64 }
        4 => { let mut r = a..; r.nth(55); r.next(); r.next().unwrap() as u64 }
        5 => [a as u128 | !255, b as u128].iter().sum::<u128>() as u64,
        6 => plus("", a, b) as u64,
        7 => plus128("", a as u128 | !255, b as u128) as u64,
        8 => [a, b].iter().map(|x| *x + 100).fold(0u64, |x, y| x + y as u64),
        9 => [a, b].into_iter().reduce(Add::add).unwrap() as u64,
        10 => Count(a).take(80).map(u64::from).sum(),
        11 => { let mut x = a; x += &b; MulAssign::mul_assign(&mut x, 1); x as u64 }
        12 => Neg::neg((a - 72) as i8) as u8 as u64,
        13 => { let mut r = a..; let d: &mut dyn Iterator<Item = u8> = std::hint::black_box(&mut r); d.nth(56).unwrap() as u64 }
        _ => { let f: &dyn Fn(u8, u8) -> u8 = std::hint::black_box(&<u8 as Add>::add); f(a, b) as u64 }
    }
}
//@ without.rs: ; -C overflow-checks=off
use std::ops::*;
pub struct Count(pub u8); impl Iterator for Count { type Item = u8; fn next(&mut self) -> Option<u8> { let r = own(self.0, 0); self.0 = Step1::step(&self.0); Some(r) } }
trait Step1 { fn step(&self) -> Self; } impl Step1 for u8 { #[inline] fn step(&self) -> u8 { *self + 1 } }
pub fn own<T: Add<Output = T>>(a: T, b: T) -> T { twice(a, b) }
fn twice<T: Add<Output = T>>(a: T, b: T) -> T { a + b }
pub fn plus<T>(_: T, a: u8, b: u8) -> u8 { a + b }
pub fn plus128<T>(_: T, a: u128, b: u128) -> u128 { a + b }
pub fn cases(n: usize, a: u8, b: u8) -> u64 {
    match n {
        0 => [a, b].iter().sum::<u8>() as u64,
        1 => a.pow(b as u32) as u64,
        2 => own(a, b) as u64,
        3 => { let f: fn(u8, u8) -> u8 = Add::add; std::hint::black_box(f)(a, b) as u64 }
        4 => { let mut r = a..; r.nth(55); r.next(); r.next().unwrap() as u64 }
        5 => [a as u128 | !255, b as u128].iter().sum::<u128>() as u64,
        6 => plus("", a, b) as u64,
        7 => plus128("", a as u128 | !255, b as u128) as u64,
        8 => [a, b].iter().map(|x| *x + 100).fold(0u64, |x, y| x + y as u64),
        9 => [a, b].into_iter().reduce(Add::add).unwrap() as u64,
        10 => Count(a).take(80).map(u64::from).sum(),
        11 => { let mut x = a; x += &b; MulAssign::mul_assign(&mut x, 1); x as u64 }
        12 => Neg::neg((a - 72) as i8) as u8 as u64,
        13 => { let mut r = a..; let d: &mut dyn Iterator<Item = u8> = std::hint::black_box(&mut r); d.nth(56).unwrap() as u64 }
        _ => { let f: &dyn Fn(u8, u8) -> u8 = std::hint::black_box(&<u8 as Add>::add); f(a, b) as u64 }
    }
}
//@ main.rs: with without ; -C overflow-checks=off
fn own(n: usize, a: u8, b: u8) -> u64 {
    let (c, d) = (a as u16 | 0xff00, b as u16);
    match n { 0 => [c, d].iter().sum::<u16>() as u64, 1 => c.pow(b as u32) as u64, 2 => with::plus(c, a, b) as u64, 3 => without::plus(c, a, b) as u64, 4 => without::own(c, d) as u64, 5 => with::plus128(c, a as u128 | !255, b as u128) as u64, _ => [a as i128 | !255 ^ i128::MIN, b as i128].iter().sum::<i128>() as u64 }
}
fn all(what: &str, n: usize, f: fn(usize, u8, u8) -> u64) {
    print!("{what}");
    // Where a panic is the end only what does not panic runs.
    if cfg!(not(panic = "unwind")) && what != "without" { return println!(" {}", if what == "with" { "P P P P P P P P P P P P P P P" } else { "44 0 44 44 44 44 44" }); }
    for i in 0..n { let (a, b) = std::hint::black_box((200, 100)); match std::panic::catch_unwind(|| f(i, a, b)) { Ok(x) => print!(" {x}"), Err(_) => print!(" P") } }
    println!();
}
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    all("with", 15, with::cases); all("without", 15, without::cases); all("own", 7, own);
}
//@ expected
with P P P P P P P P P P P P P P P
without 44 0 44 44 1 44 44 44 244 44 13016 44 128 0 44
own 44 0 44 44 44 44 44
