//@ k.rs
extern crate proc_macro;
use proc_macro::*;
/// `joined!(a b { .. })`: `ab` stands for `NAME` in what is in the braces.
#[proc_macro]
pub fn joined(i: TokenStream) -> TokenStream {
    let l: Vec<TokenTree> = i.into_iter().collect();
    let name = std::format!("{}{}", l[0], l[1]);
    fn go(s: TokenStream, name: &str) -> TokenStream {
        s.into_iter().map(|t| match t {
            TokenTree::Ident(i) if i.to_string() == "NAME" => TokenTree::Ident(Ident::new(name, i.span())),
            TokenTree::Group(g) => TokenTree::Group(Group::new(g.delimiter(), go(g.stream(), name))),
            t => t,
        }).collect()
    }
    let TokenTree::Group(g) = &l[2] else { panic!("no group") };
    go(g.stream(), &name)
}
#[proc_macro_derive(Error)]
pub fn error(i: TokenStream) -> TokenStream {
    let n = i.into_iter().filter_map(|t| if let TokenTree::Ident(i) = t { Some(i.to_string()) } else { None }).skip_while(|n| n != "enum").nth(1).unwrap();
    std::format!("impl std::error::Error for {n} {{}}").parse().unwrap()
}
/// Names a library that the crate itself does not.
#[proc_macro]
pub fn with_std(_: TokenStream) -> TokenStream {
    "const _: () = { extern crate std; trait P { fn d(&self) -> usize; } impl P for std::string::String { fn d(&self) -> usize { std::string::String::from(\"abc\").len() } } };".parse().unwrap()
}
/// No two calls have the same text for the place of the call.
#[proc_macro]
pub fn place(_: TokenStream) -> TokenStream {
    let t = std::format!("{:?}", Span::call_site());
    TokenTree::Literal(Literal::string(&t)).into()
}
#[proc_macro]
pub fn same_tokens(i: TokenStream) -> TokenStream { i }
#[proc_macro_attribute]
pub fn same(_: TokenStream, i: TokenStream) -> TokenStream { i }
//@ bare.rs: k
#![no_std]
k::with_std!();
#[macro_export]
macro_rules! pick { ($($i:item)*) => { $($i)* } }
pub fn two() -> u8 { 2 }
//@ mod x.rs
macro_rules! seven { () => { 7 } }
macro_rules! fns { ($($n:ident)*) => { $(pub fn $n() -> u8 { seven!() })* } }
fns! { a b }
pub fn c() -> u8 { seven!() + 1 }
// This file is read when a macro has made its `mod`, and nothing before it says that there are calls in it.
#[cfg(all())]
#[k::same]
pub fn d() -> usize { let _ = k::place!(); 9 }
// Another file has one of this name.
bare::pick! { macro_rules! local { () => { 5 } } }
pub fn e() -> u8 { k::same_tokens!(local!()) }
//@ mod y.rs
bare::pick! { macro_rules! local { () => { 6 } } }
pub fn e() -> u8 { k::same_tokens!(local!()) }
//@ main.rs: k bare
bare::pick! { mod x; }
bare::pick! { mod y; }
mod t {
    pub trait T { fn get_a(&self) -> u8; fn get_b(&self) -> u8 { 2 } }
    impl T for u8 { fn get_a(&self) -> u8 { *self } }
    macro_rules! pass { (fn $n:ident(&$s:ident) $($r:tt)*) => { fn $n(&$s) $($r)* { (**$s).$n() } } }
    macro_rules! pass_one { ($n:ident) => { k::joined! { get_ $n { pass!(fn NAME(&self) -> u8); } } } }
    macro_rules! each { ($t:ty) => { impl T for $t { pass_one!(a); pass_one!(b); } } }
    each!(&mut dyn T);
    #[cfg(all())]
    each!(Box<dyn T>);
}
mod e {
    use k::Error;
    #[derive(Debug, Error)]
    pub enum Error { A }
    impl std::fmt::Display for Error { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("an error") } }
}
macro_rules! places { () => { [k::place!(), k::place!()] } }
fn main() {
    use t::T;
    println!("{} {} {} {} {} {} {}", x::a(), x::b(), x::c(), x::d(), x::e(), y::e(), bare::two());
    println!("{} {}", (&mut 3u8 as &mut dyn T).get_a(), (Box::new(4u8) as Box<dyn T>).get_b());
    println!("{}", Box::<dyn std::error::Error>::from(e::Error::A));
    let (p, q) = (places!(), places!());
    println!("{}", p[0] != q[0] && p[1] != q[1] && p[0] != p[1]);
}
