//@ m.rs
extern crate proc_macro;
use proc_macro::*;
/// Gives the item back, and a const with the text of both streams.
#[proc_macro_attribute]
pub fn show(a: TokenStream, i: TokenStream) -> TokenStream {
    let args: Vec<TokenTree> = a.into_iter().collect();
    let n = args[0].to_string();
    let count = |t: TokenStream| t.into_iter().count();
    let rest: TokenStream = args[1..].iter().cloned().collect();
    let mut o: TokenStream = format!("pub const {n}: (usize, usize) = ({}, {});", count(rest), count(i.clone())).parse().unwrap();
    o.extend(i);
    o
}
/// The body of a fn runs twice.
#[proc_macro_attribute]
pub fn twice(_: TokenStream, i: TokenStream) -> TokenStream {
    let mut l: Vec<TokenTree> = i.into_iter().collect();
    let Some(TokenTree::Group(g)) = l.pop() else { panic!() };
    let mut b = g.stream(); b.extend(g.stream());
    let mut n = Group::new(g.delimiter(), b); n.set_span(g.span());
    l.push(n.into());
    l.into_iter().collect()
}
#[proc_macro_attribute]
pub fn gone(_: TokenStream, _: TokenStream) -> TokenStream { TokenStream::new() }
#[proc_macro_attribute]
pub fn rename(a: TokenStream, i: TokenStream) -> TokenStream {
    let mut seen = false;
    i.into_iter().map(|t| match t { TokenTree::Ident(x) if seen => { seen = false; let TokenTree::Ident(mut n) = a.clone().into_iter().next().unwrap() else { panic!() }; n.set_span(x.span()); n.into() } TokenTree::Ident(x) => { seen = matches!(&*x.to_string(), "fn" | "struct" | "mod" | "trait"); x.into() } t => t }).collect()
}
#[proc_macro_derive(One, attributes(gone))]
pub fn one(i: TokenStream) -> TokenStream {
    let n = i.clone().into_iter().skip_while(|t| t.to_string() != "struct").nth(1).unwrap();
    // Is the helper still there?
    let k = i.into_iter().filter(|t| t.to_string() == "#").count();
    format!("impl {n} {{ pub fn one(&self) -> u32 {{ {k} }} }}").parse().unwrap()
}
//@ main.rs: m
use m::*;
extern "C" { fn putchar(c: i32) -> i32; }
fn p(mut x: u32) { let mut b = [0u8; 12]; let mut i = 0; loop { b[i] = (x % 10) as u8 + 48; i += 1; x /= 10; if x == 0 { break; } } while i > 0 { i -= 1; unsafe { putchar(b[i] as i32); } } unsafe { putchar(32); } }
fn two(x: (usize, usize)) { p(x.0 as u32); p(x.1 as u32); }
#[show(FA, a::b, "x" ..= >>= 'l' 'life)]
#[inline(never)]
fn a(x: &mut u32) -> u32 { *x += 1; *x }
#[twice]
fn b(x: &mut u32) { *x += 1; *x *= 3; }
#[m::gone]
fn b(x: u8) { error }
#[gone(anything, at { all })]
struct Never(Missing);
#[rename(better)]
mod worse { #[m::rename(good)] pub fn bad() -> u32 { 42 } pub struct S; #[cfg(any())] #[nonsense] pub struct T; }
struct T(u32);
impl T {
    #[rename(right)] pub fn wrong(&self) -> u32 { self.0 }
    #[gone] fn no() { error }
    #[twice] #[inline] fn add(&mut self) { self.0 += 10; }
    #[show(K, 1)] const C: u32 = 5;
}
trait Tr { #[rename(yes)] fn no(&self) -> u32; #[gone] fn never(); #[twice] fn dflt(&self, x: &mut u32) { *x += self.yes(); } }
#[show(IMPL)]
impl Tr for T { #[rename(yes)] fn no(&self) -> u32 { 7 } }
extern "C" { #[rename(getpid)] fn other() -> i32; }
#[rename(Good)] #[derive(One, Clone)] #[gone(helper)] struct Bad { #[gone] x: u32 }
#[derive(One)] #[rename(Second)] #[derive(Clone, Copy)] struct Second(u32);
mod via { pub use m::rename as ren; pub mod q { #[crate::via::ren(c)] pub fn wrong() -> u32 { 20 } #[super::ren(d)] pub fn wrong() -> u32 { 1 } } }
macro_rules! m { ($a:ident $v:vis $n:ident) => { #[$a($n)] $v fn other_name() -> u32 { 3 } } }
m!(rename pub from_macro);
fn main() {
    let mut x = 1;
    two(FA); p(a(&mut x)); b(&mut x); p(x);
    p(better::good()); let _ = better::S;
    let mut t = T(1); t.add(); p(t.right()); two(T::K); p(T::C); two(IMPL); t.dflt(&mut x); p(x);
    p(unsafe { getpid() > 0 } as u32);
    let g = Good { x: 8 }; p(g.clone().x); p(g.one());
    let s = Second(4); let u = s; p(s.one() + u.0); p(from_macro());
    p(via::q::c() + via::q::d());
    #[twice] fn inner(x: &mut u32) { *x += 100; }
    inner(&mut x); p(x);
    unsafe { putchar(10); }
}
