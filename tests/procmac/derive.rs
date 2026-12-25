//@ m.rs
extern crate proc_macro;
use proc_macro::*;
fn name(t: &TokenStream) -> Ident {
    let mut it = t.clone().into_iter();
    while let Some(x) = it.next() { if let TokenTree::Ident(i) = &x { if matches!(&*i.to_string(), "struct" | "enum" | "union") { if let Some(TokenTree::Ident(n)) = it.next() { return n; } } } }
    panic!("no name")
}
/// Counts what it is given.
#[proc_macro_derive(Count, attributes(count))]
pub fn count(i: TokenStream) -> TokenStream {
    fn walk(t: TokenStream, n: &mut [u32; 4]) { for x in t { match x { TokenTree::Group(g) => { n[0] += 1; walk(g.stream(), n) } TokenTree::Ident(_) => n[1] += 1, TokenTree::Punct(_) => n[2] += 1, TokenTree::Literal(_) => n[3] += 1 } } }
    let (id, mut n) = (name(&i), [0; 4]);
    walk(i, &mut n);
    // By hand, as `quote!` would.
    let mut o = TokenStream::new();
    let word = |s: &str| TokenTree::from(Ident::new(s, Span::call_site()));
    o.extend([word("impl"), id.into()]);
    let body = format!("pub const COUNT: [u32; 4] = {n:?}; pub fn count() -> u32 {{ Self::COUNT.iter().sum() }}");
    o.extend([TokenTree::from(Group::new(Delimiter::Brace, body.parse().unwrap()))]);
    o
}
#[proc_macro_derive(Fields)]
pub fn fields(i: TokenStream) -> TokenStream {
    let id = name(&i);
    let Some(TokenTree::Group(g)) = i.into_iter().last() else { panic!() };
    // The names in front of single colons.
    let l: Vec<TokenTree> = g.stream().into_iter().collect();
    let names: Vec<String> = l.windows(2).filter_map(|w| match w { [TokenTree::Ident(i), TokenTree::Punct(p)] if p.as_char() == ':' && p.spacing() == Spacing::Alone => Some(format!("{:?}", i.to_string())), _ => None }).collect();
    format!("impl {id} {{ pub const FIELDS: [&'static str; {}] = [{}]; }}", names.len(), names.join(",")).parse().unwrap()
}
#[proc_macro_derive(Debug)]
pub fn debug(i: TokenStream) -> TokenStream { let id = name(&i); format!("impl {id} {{ pub fn debug(&self) -> u32 {{ 77 }} }}").parse().unwrap() }
//@ main.rs: m
use m::Count;
use m::Fields as Names;
extern "C" { fn putchar(c: i32) -> i32; }
fn p(mut x: u32) { let mut b = [0u8; 12]; let mut i = 0; loop { b[i] = (x % 10) as u8 + 48; i += 1; x /= 10; if x == 0 { break; } } while i > 0 { i -= 1; unsafe { putchar(b[i] as i32); } } unsafe { putchar(32); } }
fn s(t: &str) { for c in t.as_bytes() { unsafe { putchar(*c as i32); } } p(t.len() as u32); }
/// Some text: "quoted" 'c' \ back
#[derive(Clone, Count, Copy)]
#[count(x = 1, "text", 0x1F_u8)]
struct A { a: u32, #[count] b: Option<&'static str> }
#[derive(Names, Count)]
#[allow(dead_code)]
struct B { x: &'static [u8; 3 + 4], #[cfg(any())] gone: Vec<Option<u8>, [u8; 2]>, #[cfg_attr(all(), doc = "x", allow(unused))] pub(crate) y_z: fn(u8, u8) -> u8 }
#[cfg_attr(all(), derive(m::Count), derive(Clone))]
#[repr(u8)] enum E { #[allow(unused)] P(u8), #[cfg(any())] Q, R { v: i32 } = 7 }
#[derive(::m::Count)]
union U { a: u8, b: i8 }
macro_rules! make { ($n:ident, $t:ty, $e:expr) => { #[derive(Count)] pub struct $n { v: $t, w: [u8; $e] } } }
make!(M, (u8, u8), 1 + 2);
mod inner {
    #[derive(m::Debug)]
    pub struct X;
    #[derive(Debug)]
    pub struct Y;
    pub mod deep { use super::super::Names; #[derive(Names)] pub struct Z { pub first: u8, pub second: u8 } }
}
fn main() {
    // rustc gives some brackets that cannot be seen around `$t`.
    for l in [A::COUNT, B::COUNT, E::COUNT, U::COUNT] { for x in l { p(x); } }
    p(M::COUNT[3]);
    for x in B::FIELDS { s(x); }
    for x in inner::deep::Z::FIELDS { s(x); }
    p(inner::X.debug());
    let a = A { a: 1, b: None }; let b = a; p(a.a + b.a); let _ = (b.b, inner::Y);
    let e = E::P(1); if let E::P(x) = e.clone() { p(x as u32); }
    use std::cmp::PartialEq as Same;
    #[derive(Count, Clone, Same)]
    struct Local(#[count] u8);
    p((Local(1) == Local(1)) as u32);
    p(Local::count()); p(Local(9).clone().0 as u32);
    { #[derive(Names)] struct Block { q: u8 } p(Block { q: 5 }.q as u32); s(Block::FIELDS[0]); }
    unsafe { putchar(10); }
}
