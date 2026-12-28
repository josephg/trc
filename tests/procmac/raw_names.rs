//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro]
pub fn back(i: TokenStream) -> TokenStream { i }
#[proc_macro]
pub fn each(i: TokenStream) -> TokenStream { i.into_iter().collect() }
#[proc_macro]
pub fn text(i: TokenStream) -> TokenStream { format!("{:?}", i.to_string()).parse().unwrap() }
// Names that it makes itself.
#[proc_macro]
pub fn made(_: TokenStream) -> TokenStream { "[which!(r#foo), which!(foo), which!(r#only_here), which!(r#match)]".parse().unwrap() }
#[proc_macro]
pub fn new(_: TokenStream) -> TokenStream {
    let call = |i: Ident| {
        let of = TokenStream::from(TokenTree::from(i));
        [TokenTree::from(Ident::new("which", Span::call_site())), Punct::new('!', Spacing::Alone).into(), Group::new(Delimiter::Parenthesis, of).into(), Punct::new(',', Spacing::Alone).into()]
    };
    let names = [Ident::new_raw("foo", Span::call_site()), Ident::new("foo", Span::call_site()), Ident::new_raw("foo", Span::mixed_site())];
    TokenTree::from(Group::new(Delimiter::Bracket, names.into_iter().flat_map(call).collect())).into()
}
//@ main.rs: m
macro_rules! which {
    (r#foo) => { "raw" };
    (foo) => { "plain" };
    ($t:tt) => { stringify!($t) };
}
macro_rules! through { () => { (m::back!(which!(r#foo)), m::each!(which!(r#foo)), m::each!(which!(foo)), m::text!(r#foo foo r#bar r#type)) }; }
fn main() {
    println!("{:?}", through!());
    println!("{} {} {}", m::back!(which!(r#foo)), m::each!(which!(foo)), m::text!(r#foo foo r#bar));
    println!("{:?} {:?}", m::made!(), m::new!());
}
