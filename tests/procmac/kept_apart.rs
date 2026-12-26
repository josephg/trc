// What a macro wrote as `:` and `::` with a space between is not `::` and `:` for the next macro (rkyv).
//@ m.rs
extern crate proc_macro; use proc_macro::*;
fn show(l: TokenStream, out: &mut String) {
    for t in l {
        match t {
            TokenTree::Group(g) => { out.push('['); show(g.stream(), out); out.push(']'); }
            TokenTree::Punct(p) => { out.push(p.as_char()); if p.spacing() == Spacing::Alone { out.push(' '); } }
            t => { out.push_str(&t.to_string()); out.push(' '); }
        }
    }
}
fn colon(s: Spacing) -> TokenTree { Punct::new(':', s).into() }
#[proc_macro] pub fn shown(i: TokenStream) -> TokenStream { let mut s = String::new(); show(i, &mut s); TokenTree::from(Literal::string(&s)).into() }
#[proc_macro] pub fn makes(i: TokenStream) -> TokenStream {
    let mut l: Vec<TokenTree> = vec![colon(Spacing::Alone), colon(Spacing::Joint), colon(Spacing::Alone)];
    l.push(Ident::new("q", Span::call_site()).into());
    l.extend([TokenTree::from(Punct::new('&', Spacing::Alone)), Punct::new('&', Spacing::Alone).into()]);
    l.extend(i);
    let l: TokenStream = l.into_iter().collect();
    let mut r: TokenStream = "m::shown!".parse().unwrap();
    r.extend([TokenTree::from(Group::new(Delimiter::Parenthesis, l))]);
    r
}
//@ main.rs: m
macro_rules! by_rule { ($t:tt $($r:tt)*) => { m::shown!($t : ::a $($r)* T < <T) }; }
fn main() {
    println!("{}", m::makes!(a: ::b :: c = d));
    println!("{}", m::shown!(a: ::b, c::d < <e>::f));
    println!("{}", by_rule!(x = = & &));
}
