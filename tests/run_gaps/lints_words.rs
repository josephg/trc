// What stands in the text, in a form that no lint complains of.
#![deny(unused_lifetimes, single_use_lifetimes, keyword_idents, unused_attributes, unused_macros)]
use std::fmt::Display;

struct Pair<'a> { left: &'a str, right: &'a str }
impl<'a> Pair<'a> {
    fn longer(&self) -> &'a str { if self.left.len() >= self.right.len() { self.left } else { self.right } }
}
impl Display for Pair<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{}-{}", self.left, self.right) }
}

fn first<'a, 'b: 'a>(x: &'a str, _y: &'b str) -> &'a str { x }
fn fixed<'a>() -> &'a str { "fixed" }
fn hold<'a, T>(x: T) -> usize where T: Iterator<Item = &'a str> { x.count() }
fn apply(f: for<'a> fn(&'a str) -> &'a str) -> usize { f("four").len() }
fn same(x: &str) -> &str { x }

macro_rules! outer { ($x:expr) => { inner!($x) + 1 } }
macro_rules! inner { ($x:expr) => { $x * 2 } }

trait Size {
    fn size(&self) -> usize;
    #[inline]
    fn twice(&self) -> usize { self.size() * 2 }
}
impl Size for str { #[inline] fn size(&self) -> usize { self.len() } }

#[cold]
fn rare() -> u8 { 1 }

#[cfg_attr(all(), inline)]
fn r#gen() -> u8 { rare() + 1 }

fn main() {
    let p = Pair { left: "ab", right: "abc" };
    println!("{p} {} {} {}", p.longer(), first("x", "y"), fixed());
    println!("{} {} {}", hold(["a", "b"].into_iter()), apply(same), outer!(3));
    println!("{} {}", "four".twice(), r#gen());
    'outer: loop { loop { break 'outer; } }
}
