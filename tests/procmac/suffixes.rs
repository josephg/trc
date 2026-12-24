//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro]
pub fn back(i: TokenStream) -> TokenStream { i.into_iter().collect() }
#[proc_macro]
pub fn texts(i: TokenStream) -> TokenStream { let l: Vec<String> = i.into_iter().map(|t| t.to_string()).collect(); format!("{:?}", l.join(" | ")).parse().unwrap() }
#[proc_macro]
pub fn parsed(i: TokenStream) -> TokenStream {
    let l = ["1foo", "\"a\"b", "'c'd", "1.5foo", "0x1fz", "b\"q\"r", "r\"a\"s", "-1foo", "b'x'y", "1e3x", "c\"x\"t", "r#\"a\"#s"].map(|t| t.parse::<Literal>().map_or("none".to_string(), |l| l.to_string()));
    format!("{:?}", l.join(" | ")).parse().unwrap()
}
#[proc_macro_attribute]
pub fn same(_: TokenStream, i: TokenStream) -> TokenStream { i.into_iter().collect() }
//@ main.rs: m
macro_rules! count { ($($t:tt)*) => { [$(stringify!($t)),*].len() } }
macro_rules! text { ($($t:tt)*) => { concat!($(stringify!($t), " "),*) } }
macro_rules! units { ($($l:literal)*) => { [$(stringify!($l)),*] } }
#[m::same]
fn inside() -> &'static str { stringify!("a"b 1foo) }
fn main() {
    println!("{}", m::texts!(1foo "a"b 'c'd 1.5foo 0x1fz b"q"r r"a"s b'x'y 1e3x c"x"t));
    println!("{}", m::parsed!());
    println!("{} {}", m::back!(count!(1foo "a"b 'c'd 1.5foo 0x1fz b"q"r r"a"s b'x'y 1e3x c"x"t)), inside());
    println!("{}", m::back!(text!(1foo "a"b 'c'd 1.5foo 0x1fz b"q"r r"a"s b'x'y 1e3x c"x"t)));
    println!("{:?}", m::back!(units!(1foo "a"b 'c'd)));
}
