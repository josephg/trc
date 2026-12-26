//@ m.rs
// As `proc-macro-hack` does it: a derive makes the macro that the block then calls, also in the value of a `static`.
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_derive(hacked)]
pub fn hacked(input: TokenStream) -> TokenStream {
    let l: Vec<TokenTree> = input.into_iter().collect();
    let n = l.iter().map(|t| t.to_string().matches('+').count()).sum::<usize>();
    let output: TokenStream = format!("{n}").parse().unwrap();
    let group = |d, s| TokenTree::Group(Group::new(d, s));
    let punct = |c, s| TokenTree::Punct(Punct::new(c, s));
    let name = |s| TokenTree::Ident(Ident::new(s, Span::call_site()));
    TokenStream::from_iter(vec![
        name("macro_rules"), punct('!', Spacing::Alone), name("proc_macro_call"),
        group(Delimiter::Brace, TokenStream::from_iter(vec![group(Delimiter::Parenthesis, TokenStream::new()), punct('=', Spacing::Joint), punct('>', Spacing::Alone), group(Delimiter::Brace, output)])),
    ])
}
//@ main.rs: m
macro_rules! plus {
    ($($proc_macro:tt)*) => {{
        #[derive(m::hacked)]
        #[allow(dead_code)]
        enum ProcMacroHack { Value = (stringify! { $($proc_macro)* }, 0).1, }
        proc_macro_call!()
    }};
}
static OUTER: u8 = plus!(+ +);
fn f() -> u8 {
    static INNER: u8 = plus!(+ + +) + plus!(+);
    const C: u8 = plus!(+) + 1;
    INNER * 10 + C
}
fn main() {
    println!("{} {} {}", OUTER, f(), plus!(+ + + + +));
}
