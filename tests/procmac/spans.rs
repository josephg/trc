//@ m.rs
extern crate proc_macro;
use proc_macro::*;
fn text(s: &str) -> TokenStream { TokenTree::from(Literal::string(s)).into() }
/// How the tokens are written when they are a text again.
#[proc_macro]
pub fn show(i: TokenStream) -> TokenStream { text(&i.to_string()) }
/// The same without the spaces of the source: what a macro has made.
#[proc_macro]
pub fn made(i: TokenStream) -> TokenStream {
    fn again(i: TokenStream) -> TokenStream {
        i.into_iter().map(|t| match t {
            TokenTree::Group(g) => TokenTree::from(Group::new(g.delimiter(), again(g.stream()))),
            TokenTree::Punct(p) => Punct::new(p.as_char(), p.spacing()).into(),
            TokenTree::Ident(i) => Ident::new(&i.to_string(), Span::call_site()).into(),
            t => t,
        }).collect()
    }
    text(&again(i).to_string())
}
/// Where each tree starts and ends, and its source.
#[proc_macro]
pub fn places(i: TokenStream) -> TokenStream {
    let mut o = String::new();
    for t in i {
        let s = t.span();
        o += &format!("{}:{}-{}:{} {:?}\n", s.start().line(), s.start().column(), s.end().line(), s.end().column(), s.source_text());
        if let TokenTree::Group(g) = t { o += &format!("  {:?} {:?}\n", g.span_open().source_text(), g.span_close().source_text()); }
    }
    text(&o)
}
#[proc_macro]
pub fn errors(_: TokenStream) -> TokenStream {
    let mut o = String::new();
    for s in ["a )", "a b", "'a' }", "{ a }", "]"] { o += &match s.parse::<TokenStream>() { Ok(t) => format!("{}\n", t), Err(e) => format!("error: {e}\n") }; }
    text(&o)
}
/// Tokens from a text are where the whole call is.
#[proc_macro]
pub fn again(i: TokenStream) -> TokenStream { i.to_string().parse().unwrap() }
#[proc_macro]
pub fn call(i: TokenStream) -> TokenStream { let t = i.into_iter().next().unwrap(); text(&format!("{:?} {:?}", t.span().source_text(), Span::call_site().source_text())) }
#[proc_macro]
pub fn id(i: TokenStream) -> TokenStream { i }
//@ main.rs: m
macro_rules! first { ($($t:tt)*) => { println!("{}", m::show!($($t)*)); println!("{}", m::made!($($t)*)); } }
fn main() {
    first! { impl<'a, T: Clone> Tr for &'a T { fn f(&self, x: u8) -> Vec<u8> { if !x { g!(x); } (**self).f(x); x.y[0] .. 5 } } }
    first! { struct A { a: u8, b: (u8,), } #[x(y)] #[inline] pub(crate) fn f() where T: X {} }
    first! { match x { A | B if a && b => {} _ => return, } loop {} 'l: while a < b && c >= d { x += 1; continue 'l } }
    first! { aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb (ccccccccccccccccccc, dddddddddddd) [eeeeeeeeeeeeeeeeeeeee; 10] { ffffffffffffffffffffffffffff; gggggggggggggggggggggggg } }
    println!("{}", m::places!(a + b.c (d,
        e) "s
t" { f { g } } [] 'x' 'life 1.5));
    println!("{}", m::errors!());
    println!("{}", m::call!(a b));
    println!("{}", m::again!(m::call!(a b)));
    // A macro in a body that calls a macro of another program.
    macro_rules! inner { ($($t:tt)*) => { m::id! { let v = $($t)*; } println!("{v}"); } }
    inner!(1 + 2);
}
