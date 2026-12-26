// The macro in the attribute is not known yet when the derive could run: it runs once all the same (bottom, whose
// command line is made by clap and has texts by `indoc!`).
//@ mac.rs
extern crate proc_macro;
use proc_macro::TokenStream;
#[proc_macro_derive(Told, attributes(told))]
pub fn told(item: TokenStream) -> TokenStream {
    let text = item.to_string();
    let name = text.split_whitespace().skip_while(|x| *x != "struct").nth(1).unwrap().to_string();
    format!("impl Told for {name} {{ fn told() -> usize {{ {} }} }}", text.matches("text !").count() + text.matches("text!").count())
        .parse()
        .unwrap()
}
#[proc_macro]
pub fn text(item: TokenStream) -> TokenStream {
    item
}
//@ main.rs: mac
use mac::text;
use mac::*;
trait Told {
    fn told() -> usize;
}
#[derive(Told)]
#[allow(dead_code)]
struct Args {
    #[told(help = text! { "a" })]
    a: u8,
    b: [u8; text!(3)],
}
fn main() {
    println!("{}", Args::told());
}
