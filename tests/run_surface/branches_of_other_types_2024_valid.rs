// edition: 2024
// What the branches of `if .. else if ..` are together is found from the right, as each `else if` is an expression of its own.
use std::borrow::Cow;
struct D(u8);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0) } }
impl D { fn is(&self, n: u8) -> bool { self.0 == n } }
fn four<'a>(r: u8, c: &'a Cow<'a, [u8]>, v: &'a Vec<u8>) -> usize {
    let b = if D(1).is(r) { c } else if D(2).is(r) { &[] } else if D(3).is(r) { v } else { &c[1..] };
    b.len()
}
fn numbers(r: u8) -> u8 { let b = if r == 1 { 1u8 } else if r == 2 { 3 } else if r == 4 { return 9 } else { 5 }; b }
fn first(r: u8, c: &Vec<u8>) -> usize { let b = if r == 1 { c } else if r == 2 { c } else { &c[1..] }; b.len() }
fn middle(r: u8, c: &Vec<u8>) -> usize { let b = if r == 1 { c } else if r == 2 { &c[2..] } else if r == 0 { &c[3..] } else { &c[1..] }; b.len() }
fn arms(r: u8, c: &Vec<u8>) -> usize { let b = match r { 1 => c, 2 => &c[2..], 0 => &c[3..], _ => &c[1..] }; b.len() }
fn one(x: &u8) -> &u8 { x }
fn two(x: &u8) -> &u8 { if *x > 1 { &7 } else { x } }
macro_rules! k { ($a:literal) => { $a.pow(2) - $a } }
macro_rules! e { ($a:literal) => { match -3 { $a => 1, _ => 0 } } }
#[derive(Debug)] enum E { A, B, C }
impl Clone for E { fn clone(&self) -> E { match self { E::A => E::B, E::B => E::C, E::C => E::A } } }
fn main() {
    let v = vec![1, 2, 3, 4];
    for i in 0..5 {
        let c: Cow<[u8]> = Cow::Borrowed(&v[1..]);
        println!("{} {} {} {} {}", four(i, &c, &v), numbers(i), first(i, &v), middle(i, &v), arms(i, &v));
    }
    let l: [_; 2] = [one, two]; println!("{} {}", l[0](&3), l[1](&3));
    let l = vec![std::mem::size_of::<u8>, std::mem::size_of::<u16>]; println!("{} {}", l[0](), l[1]());
    println!("{} {} {}", k!(-3i32), e!(-3), e!(3));
    println!("{:?} {:?}", E::A.clone(), Clone::clone(&E::B));
    let a: [_; 1] = [D(9); _]; println!("{} {}", a[0].0, f32::from(1.5));
}
