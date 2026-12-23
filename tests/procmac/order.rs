//@ m.rs
extern crate proc_macro;
use proc_macro::*;
use std::sync::atomic::{AtomicU32, Ordering::*};
static N: AtomicU32 = AtomicU32::new(0);
std::thread_local! { static L: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(vec![]) }; }
fn next(what: &str) -> u32 { L.with_borrow_mut(|l| l.push(what.into())); N.fetch_add(1, Relaxed) }
/// How often the macros of this crate have been called.
#[proc_macro]
pub fn count(i: TokenStream) -> TokenStream { TokenTree::from(Literal::u32_unsuffixed(next(&i.to_string()))).into() }
/// All calls so far, by name.
#[proc_macro]
pub fn calls(_: TokenStream) -> TokenStream { next("calls"); TokenTree::from(Literal::string(&L.with_borrow(|l| l.join(" ")))).into() }
/// `const NAME: u32 = number;`
#[proc_macro]
pub fn item(i: TokenStream) -> TokenStream { let n = next(&i.to_string()); format!("pub const {i}: u32 = {n};").parse().unwrap() }
/// Calls `count!` in what it makes, in between two more numbers.
#[proc_macro]
pub fn again(i: TokenStream) -> TokenStream { let n = next(&i.to_string()); format!("({n}, count!(in_{i}), count!(in2_{i}))").parse().unwrap() }
/// The same with items.
#[proc_macro]
pub fn items(i: TokenStream) -> TokenStream { let n = next(&i.to_string()); format!("pub const {i}: u32 = {n}; item!({i}_A); pub mod {i}_M {{ use m::*; item!(B); pub fn f() -> u32 {{ count!({i}_f) }} }} item!({i}_C);").parse().unwrap() }
#[proc_macro_derive(Id, attributes(id))]
pub fn id(i: TokenStream) -> TokenStream {
    let name = i.into_iter().filter_map(|t| if let TokenTree::Ident(i) = t { Some(i.to_string()) } else { None }).skip_while(|t| t != "struct").nth(1).unwrap();
    let n = next(&name); format!("impl {name} {{ pub const ID: u32 = {n}; pub fn more() -> u32 {{ m::count!(more_{name}) }} }}").parse().unwrap()
}
#[proc_macro_derive(Id2)]
pub fn id2(i: TokenStream) -> TokenStream {
    let name = i.into_iter().filter_map(|t| if let TokenTree::Ident(i) = t { Some(i.to_string()) } else { None }).skip_while(|t| t != "struct").nth(1).unwrap();
    let n = next(&format!("{name}2")); format!("impl {name} {{ pub const ID2: u32 = {n}; }}").parse().unwrap()
}
/// Leaves the item, and adds a constant.
#[proc_macro_attribute]
pub fn tag(a: TokenStream, i: TokenStream) -> TokenStream { let n = next(&a.to_string()); let mut o: TokenStream = format!("pub const {a}: u32 = {n};").parse().unwrap(); o.extend(i); o }
//@ k.rs
extern crate proc_macro;
use proc_macro::*;
use std::sync::atomic::{AtomicU32, Ordering::*};
static N: AtomicU32 = AtomicU32::new(100);
#[proc_macro]
pub fn count2(_: TokenStream) -> TokenStream { TokenTree::from(Literal::u32_unsuffixed(N.fetch_add(1, Relaxed))).into() }
//@ mod inner.rs
use m::*;
item!(FILE1);
pub fn f() -> (u32, u32) { (count!(file2), count!(file3)) }
pub mod deep { m::item!(FILE4); }
//@ main.rs: m k
use m::{again, calls, count, item, items, tag, Id, Id2};
use k::count2 as other;
extern "C" { fn putchar(c: i32) -> i32; }
fn p(n: u32) { if n > 9 { p(n / 10); } unsafe { putchar(48 + n as i32 % 10); } }
fn l(l: &[u32]) { let mut i = 0; while i < l.len() { p(l[i]); unsafe { putchar(32); } i += 1; } unsafe { putchar(10); } }
fn s(t: &str) { let t = t.as_bytes(); let mut i = 0; while i < t.len() { unsafe { putchar(t[i] as i32); } i += 1; } unsafe { putchar(10); } }
/// A list.
struct V([u32; 16], usize);
impl V { fn push(&mut self, x: u32) { self.0[self.1] = x; self.1 += 1; } }
fn early() -> [u32; 3] { [count!(e1), count!(e2), other!()] }
item!(FIRST);
mod inner;
macro_rules! two { ($a:expr) => { ($a, count!(two), count!(two)) }; }
macro_rules! thing { ($n:ident) => { mod $n { m::item!(X); pub fn f() -> u32 { m::count!(thing) } } }; }
macro_rules! lazy { ($($t:tt)*) => { $($t)* }; }
macro_rules! never { ($a:ident) => { 1 }; ($($t:tt)*) => { $crate::two!($($t)*) }; }
pub(crate) use two;
thing!(one);
thing!(other_one);
mod nested {
    use m::*;
    item!(A);
    pub mod inner { use super::*; item!(B); pub fn g() -> u32 { count!(g) } }
    item!(C);
    pub fn h() -> (u32, u32) { let x = count!(r#h1); (x, count!(h2, r#fn, a . b .. c ..= d . 0)) }
}
items!(MADE);
#[derive(Id, Clone, Id2)]
struct S1 { #[id] _a: [u8; count!(field) as usize * 0 + 1] }
#[tag(T1)]
#[tag(T2)]
#[derive(Id)]
struct S2;
#[cfg(any())]
mod gone { m::item!(GONE); }
#[tag(T3)]
fn tagged() -> u32 { count!(tagged) }
struct W<T>(T);
impl W<u32> {
    const K: u32 = count!(assoc);
    fn m(&self) -> u32 { #[cfg(any())] { return count!(gone2); } count!(method) + self.0 }
}
trait Tr { const D: u32 = count!(default); fn t() -> u32 { count!(tr) } }
impl Tr for u8 {}
fn blocks() -> V {
    let mut v = V([0; 16], 0);
    v.push(count!(b1));
    #[cfg(any())]
    let _y = count!(gone3);
    if v.0[0] > 0 { macro_rules! loc { () => { count!(loc) }; } v.push(loc!()); v.push(loc!()); }
    #[tag(LOCAL)]
    fn inside() -> u32 { count!(inside) }
    v.push(inside());
    v.push(LOCAL);
    v.push(m::count!(path));
    v.push(lazy!({ let a = count!(lazy1); a + 0 * count!(lazy2) }));
    { use m::count as c; v.push(c!(renamed)); }
    match v.1 { 0 => v.push(count!(arm)), #[cfg(any())] 1 => v.push(count!(gone4)), _ => {} }
    v.push((|| count!(closure))());
    v
}
fn main() {
    l(&early()); l(&[FIRST]);
    let three = |x: (u32, u32, u32)| l(&[x.0, x.1, x.2]);
    three(again!(ag)); three(again!(ag));
    three(two!(count!(arg))); three(two!(0));
    three(never!(count!(nv))); l(&[never!(x)]);
    l(&[one::X, one::f(), other_one::X, other_one::f()]);
    let h = nested::h();
    l(&[nested::A, nested::inner::B, nested::C, nested::inner::g(), h.0, h.1]);
    l(&[MADE, MADE_A, MADE_M::B, MADE_M::f(), MADE_C]);
    l(&[S1::ID, S1::more(), S1::ID2, S1 { _a: [0] }.clone()._a.len() as u32]);
    l(&[T1, T2, S2::ID, S2::more(), T3, tagged()]);
    l(&[W::<u32>::K, W(0).m(), u8::D, u8::t()]);
    let v = blocks(); l(&v.0[..v.1]);
    let f = inner::f(); l(&[inner::FILE1, f.0, f.1, inner::deep::FILE4]);
    s(concat!("a", count!(concat), "b")); s(stringify!(count!(str)));
    l(&[other!(), LATE]);
    assert_eq!(count!(as1), count!(as1) - 1);
    s(calls!());
}
item!(LATE);
