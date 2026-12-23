//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_derive(Name, attributes(name))]
pub fn name(i: TokenStream) -> TokenStream {
    let n = i.into_iter().skip_while(|t| t.to_string() != "struct").nth(1).unwrap();
    format!("impl base::Name for {n} {{ const NAME: &'static str = {:?}; }}", n.to_string()).parse().unwrap()
}
#[proc_macro]
pub fn seven(_: TokenStream) -> TokenStream { "7".parse().unwrap() }
#[proc_macro]
pub fn make(i: TokenStream) -> TokenStream { format!("pub struct {i}(pub u32);").parse().unwrap() }
#[proc_macro_attribute]
pub fn same(_: TokenStream, i: TokenStream) -> TokenStream { i }
//@ n.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro]
pub fn seven(_: TokenStream) -> TokenStream { "8".parse().unwrap() }
/// As `serde_derive` does it: only the text of the fields is looked at.
#[proc_macro_derive(Docs)]
pub fn docs(i: TokenStream) -> TokenStream {
    fn walk(t: TokenStream, l: &mut Vec<String>) { let t: Vec<TokenTree> = t.into_iter().collect(); for w in t.windows(3) { if w[0].to_string() == "doc" && w[1].to_string() == "=" { l.push(w[2].to_string()); } } for t in t { if let TokenTree::Group(g) = t { walk(g.stream(), l); } } }
    let n = i.clone().into_iter().skip_while(|t| t.to_string() != "struct").nth(1).unwrap();
    let mut l = vec![]; walk(i, &mut l);
    format!("impl {n} {{ pub const DOCS: [&'static str; {}] = [{}]; }}", l.len(), l.join(",")).parse().unwrap()
}
//@ base.rs: m
pub use m::Name;
pub trait Name { const NAME: &'static str; fn len() -> usize { Self::NAME.len() } }
#[macro_export] macro_rules! both { ($n:ident) => { #[derive($crate::Name)] pub struct $n; pub const SEVEN: u32 = $crate::inner::seven!(); } }
pub mod inner { pub use m::*; }
m::make!(Made);
extern crate self as base;
#[derive(Name)] pub struct Here;
//@ other.rs: n
pub use n::*;
#[macro_export] macro_rules! eight { () => { $crate::seven! {} } }
//@ main.rs: base other m n
#[macro_use(make)] extern crate m as renamed;
use base::{inner, Name};
extern "C" { fn putchar(c: i32) -> i32; }
fn s(t: &str) { for c in t.bytes() { unsafe { putchar(c as i32); } } unsafe { putchar(10); } }
base::both!(Both);
#[derive(Name)] #[name(x)] struct Mine;
mod user { use base::inner::*; #[same] #[derive(Name)] pub struct Deep; pub fn f() -> u32 { seven!() } }
make!(Third);
/// First, "quoted" and \ too
/* not this one */
#[derive(other::Docs)] /** a block
 of two lines */
// nor this
#[allow(dead_code)]
//// nor this
struct D {
    /// of a field
    a: u8, /**/
    #[cfg(any())] /// gone
    b: u8,
    /*** no ***/ /// two
    /// lines
    #[cfg(all())] c: (u8, /* "/// no" */ u8)
}
fn main() {
    s(Both::NAME); s(Mine::NAME); s(user::Deep::NAME); s(base::Here::NAME);
    s(["six", "seven", "eight"][SEVEN as usize - 6]); s(["six", "seven", "eight"][user::f() as usize - 6]); s(["six", "seven", "eight"][other::eight!() - 6]); s(["six", "seven", "eight"][inner::seven!() - 6]);
    s(["zero", "one", "two", "three"][Mine::len() - Third(1).0 as usize]); let _ = base::Made(3);
    for d in D::DOCS { s(d); }
    #[derive(Name)] struct InFn; s(InFn::NAME);
    { use other::seven; s(["six", "seven", "eight"][seven!() - 6]); }
}
