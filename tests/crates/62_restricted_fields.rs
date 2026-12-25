// The impl of a derive for a type whose fields are visible in a module of its crate, made in another crate.
//@ a.rs:
macro_rules! hidden { ($($b:tt)*) => { $($b)* } }
macro_rules! rooted { ($n:ident) => { #[derive(Debug, Clone, Copy, PartialEq, Default)] pub struct $n<T>(pub(crate) T, pub(crate) u8, pub (i32, i32)); } }
rooted! { Rooted }
impl<T> Rooted<T> { pub fn new(t: T, n: u8) -> Self { Rooted(t, n, (1, 2)) } }
pub mod filter {
    pub mod set {
        #[derive(Debug, Clone, PartialEq, PartialOrd, Default)]
        pub struct Set<T> {
            pub(in crate::filter) list: Vec<T>,
            pub(in crate::filter::set) name: Option<String>,
            pub(super) max: u32,
            pub(self) min: u32,
            pub(crate) open: bool,
        }
        impl<T> Set<T> { pub fn with(mut self, t: T) -> Self { self.list.push(t); self.max += 1; self } pub fn low(mut self) -> Self { self.min += 1; self } }
        #[derive(Debug, Clone, PartialEq, Default)]
        pub struct Pair<T>(pub(in crate::filter) T, pub(in super::super::filter) u32);
        hidden! { impl<T> Pair<T> { pub fn new(t: T, n: u32) -> Self { Pair(t, n) } } }
    }
    pub fn sum(s: &set::Set<u8>) -> u32 { s.list.iter().map(|x| *x as u32).sum::<u32>() + s.max }
}
//@ main.rs: a
use a::{filter::{set::{Pair, Set}, sum}, Rooted};
fn main() {
    let one = || Set::default().with(3u8);
    println!("{} {} {}", one() == one(), one() == one().with(4), one() == one().low());
    println!("{:?} {}", one(), sum(&one().clone().with(9)));
    println!("{} {}", Pair::new("a", 1) == Pair::new("a", 1), Pair::new("a", 1) == Pair::new("a", 2));
    println!("{} {}", Rooted::new('a', 1) == Rooted::new('a', 1), Rooted::new('a', 1) == Rooted::new('a', 2));
    println!("{}", Rooted::new(1.5, 1) == Rooted::new(2.5, 1));
}
//@ expected
true false false
Set { list: [3], name: None, max: 1, min: 0, open: false } 14
true false
true false
false
