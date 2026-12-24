// What stands in the text, in a form that no lint complains of.
#![deny(dead_code, unused_lifetimes, single_use_lifetimes, keyword_idents, unused_attributes, unused_macros)]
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

fn sum<'a>(l: impl Iterator<Item = &'a u8>) -> u8 { l.sum() }
fn raw<'r#gen>(x: &'r#gen u8, _: &'r#gen u8) -> &'r#gen u8 { x }
macro_rules! named { ($gen:expr) => { $gen } }
// What the parser gives up here half way is nothing that a lint reads.
macro_rules! module { () => { mod made { pub fn b() -> u8 { 7 } } } }
struct Held<'a>(&'a u8, &'a u8);
module!();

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
    println!("{} {} {} {}", sum([1, 2].iter()), raw(&3, &4), named!(5), made::b() + { let h = Held(&1, &2); h.0 + h.1 });
    'outer: loop { loop { break 'outer; } }
}
