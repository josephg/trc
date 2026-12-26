//@ mm.rs
extern crate proc_macro; use proc_macro::*;
// `check!(CRATE, EXPR)`, as `assert!` of the crate equator: a block in it uses a trait of CRATE, which is the `$crate` of another macro.
#[proc_macro] pub fn check(t: TokenStream) -> TokenStream {
    let l: Vec<TokenTree> = t.into_iter().collect();
    let at = l.iter().position(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ',')).unwrap();
    let c: TokenStream = l[..at].iter().cloned().collect();
    let e = TokenStream::from(TokenTree::Group(Group::new(Delimiter::None, l[at + 1..].iter().cloned().collect())));
    let text = "match (&(E),) { (a,) => { if false { let _ = 1; } use C::spec::debug::Try; use C::spec::Other; let a = (&&C::spec::Wrapper(a)).wrap_debug().do_wrap(a); if !a.other() { struct Source<'a, V>(&'a V); impl<V: C::spec::Other> C::spec::Other for &Source<'_, V> {} println!(\"{}\", Source(a).0.other()); } } }";
    fill(text.parse().unwrap(), &c, &e)
}
fn fill(t: TokenStream, c: &TokenStream, e: &TokenStream) -> TokenStream {
    t.into_iter().flat_map(|t| match t {
        TokenTree::Ident(i) if i.to_string() == "C" => c.clone(),
        TokenTree::Ident(i) if i.to_string() == "E" => e.clone(),
        TokenTree::Group(g) => TokenTree::Group(Group::new(g.delimiter(), fill(g.stream(), c, e))).into(),
        t => t.into(),
    }).collect()
}
//@ eq.rs: mm
#[doc(hidden)] pub use mm as imp;
#[macro_export] macro_rules! assert { ($($t:tt)*) => { $crate::imp::check!($crate, $($t)*) } }
pub mod spec {
    #[derive(Copy, Clone)] pub struct Wrapper<T: ?Sized>(pub T);
    pub trait Other { fn other(&self) -> bool { false } }
    impl Other for bool {} impl Other for u8 { fn other(&self) -> bool { true } }
    pub mod debug {
        use super::Wrapper;
        pub struct D; pub struct N;
        impl D { pub fn do_wrap<T: ?Sized>(self, v: &T) -> &T { print!("debug "); v } }
        impl N { pub fn do_wrap<T: ?Sized>(self, v: &T) -> &T { print!("none "); v } }
        pub trait Try { type Wrap; fn wrap_debug(&self) -> Self::Wrap; }
        impl<T: std::fmt::Debug + ?Sized> Try for &Wrapper<T> { type Wrap = D; fn wrap_debug(&self) -> D { D } }
        impl<T: ?Sized> Try for Wrapper<T> { type Wrap = N; fn wrap_debug(&self) -> N { N } }
    }
}
//@ main.rs: eq
use eq::assert;
struct M; impl eq::spec::Other for M {}
trait Align { fn new(a: usize) -> Self; }
struct Run(usize);
impl Align for Run {
    fn new(a: usize) -> Self { if a != 0 { assert!(a.is_power_of_two()); } Run(a) }
}
fn both(a: u8) -> u8 { assert!(a); assert!(M); a }
fn main() { println!("{}", Run::new(4).0); println!("{}", both(5)); }
