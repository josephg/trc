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
#[proc_macro]
pub fn back(i: TokenStream) -> TokenStream { i }
#[proc_macro]
pub fn twice(i: TokenStream) -> TokenStream { let mut o = i.clone(); o.extend(TokenStream::from(TokenTree::from(Punct::new('+', Spacing::Alone)))); o.extend(i); o }
/// Makes every name again of its text, as `syn` does.
#[proc_macro_attribute]
pub fn renamed(_: TokenStream, i: TokenStream) -> TokenStream {
    i.into_iter().map(|t| match t {
        TokenTree::Ident(i) if i.to_string() != "$crate" => Ident::new(&i.to_string(), i.span()).into(),
        TokenTree::Group(g) => { let mut n = Group::new(g.delimiter(), renamed(TokenStream::new(), g.stream())); n.set_span(g.span()); n.into() }
        t => t,
    }).collect()
}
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
// Bodies that are read again where they are used.
pub fn given<T>(x: T) -> T { m::back!(x) }
#[inline] pub fn doubled(x: u32) -> u32 { let y = m::twice! { x }; #[derive(m::Name)] struct Inner; y + <Inner as Name>::len() as u32 }
macro_rules! sum { ($x:expr) => { m::twice!(m::back!($x)) } }
pub fn summed<T: Copy + core::ops::Add<Output = T>>(x: T) -> T { sum!(x) + { m::make!(L); let _ = L(1); x } }
pub mod size { pub struct N(pub u32); }
#[macro_export] macro_rules! two { ($t:ty) => { #[$crate::inner::renamed] struct Two($crate::size::N, $t); } }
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
mod size { pub struct N(pub u8); }
macro_rules! mine { () => { base::two!($crate::size::N); } }
mine!();
mod unnamed { #[allow(unused_imports)] use m::seven as _; #[allow(unused_imports)] use m::same as _; pub fn seven() {} }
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
    let two = Two(base::size::N(70000), size::N(4)); s(["", "", "", "", "four"][two.1.0 as usize]); s(if two.0.0 == 70000 { "large" } else { "small" }); unnamed::seven();
    s(Both::NAME); s(Mine::NAME); s(user::Deep::NAME); s(base::Here::NAME);
    s(["six", "seven", "eight"][SEVEN as usize - 6]); s(["six", "seven", "eight"][user::f() as usize - 6]); s(["six", "seven", "eight"][other::eight!() - 6]); s(["six", "seven", "eight"][inner::seven!() - 6]);
    s(["zero", "one", "two", "three"][Mine::len() - Third(1).0 as usize]); let _ = base::Made(3);
    for d in D::DOCS { s(d); }
    #[derive(Name)] struct InFn; s(InFn::NAME);
    let l = ["six", "seven", "eight", "nine"]; s(l[base::given(1)]); s(base::given("given")); s(l[base::doubled(1) as usize - 7]); s(l[base::summed(1) as usize - 1]); s(l[(|| base::summed(1u8))() as usize - 3]);
    { use other::seven; s(["six", "seven", "eight"][seven!() - 6]); }
}
