//@ m.rs
extern crate proc_macro;
use proc_macro::*;
#[proc_macro]
pub fn id(i: TokenStream) -> TokenStream { i }
/// Through trees and back.
#[proc_macro]
pub fn rebuild(i: TokenStream) -> TokenStream {
    i.into_iter().map(|t| match t { TokenTree::Group(g) => { let mut n = Group::new(g.delimiter(), rebuild(g.stream())); n.set_span(g.span()); TokenTree::from(n) } TokenTree::Punct(p) => { let mut n = Punct::new(p.as_char(), p.spacing()); n.set_span(p.span()); n.into() } TokenTree::Literal(l) => { let mut n: Literal = l.to_string().parse().unwrap(); n.set_span(l.span()); n.into() } t => t }).collect()
}
#[proc_macro]
pub fn trees(i: TokenStream) -> TokenStream { i.into_iter().collect() }
/// Through text and back.
#[proc_macro]
pub fn text(i: TokenStream) -> TokenStream { i.to_string().parse().unwrap() }
#[proc_macro]
pub fn len(i: TokenStream) -> TokenStream { TokenTree::from(Literal::usize_unsuffixed(i.into_iter().count())).into() }
#[proc_macro]
pub fn lits(_: TokenStream) -> TokenStream {
    let l = [Literal::u8_suffixed(200), Literal::i32_unsuffixed(-5), Literal::string("a\"\\\n'\u{e9}\0b"), Literal::character('\''), Literal::byte_string(b"x\"'\xff"), Literal::byte_character(b'\\'), Literal::f64_unsuffixed(2.0), Literal::f32_suffixed(-1.5), "0x_ff_u32".parse().unwrap(), "-7i64".parse().unwrap(), "r#\"raw \"q\" \"#".parse().unwrap()];
    let mut o = TokenStream::new();
    for x in l { o.extend([TokenTree::from(x), Punct::new(',', Spacing::Alone).into()]); }
    TokenTree::from(Group::new(Delimiter::Parenthesis, o)).into()
}
#[proc_macro]
pub fn hygiene(i: TokenStream) -> TokenStream {
    // `x` of the caller with `call_site`, its own with `mixed_site`.
    let id = |s: &str, p| TokenTree::from(Ident::new(s, p));
    let (c, m) = (Span::call_site(), Span::mixed_site());
    let mut b: TokenStream = [id("let", m), id("x", m)].into_iter().collect();
    b.extend("= 1000;".parse::<TokenStream>().unwrap());
    b.extend([id("x", c), Punct::new('+', Spacing::Alone).into(), id("x", m), Punct::new('+', Spacing::Alone).into()]);
    b.extend(i);
    TokenTree::from(Group::new(Delimiter::Brace, b)).into()
}
#[proc_macro]
pub fn fresh(i: TokenStream) -> TokenStream { let n = i.to_string(); format!("let brand_new_{n} = {n}; let y_{n} = brand_new_{n} + 1;").parse().unwrap() }
#[proc_macro]
pub fn items(i: TokenStream) -> TokenStream { let n = i.to_string(); format!("pub fn f_{n}() -> u32 {{ 11 }} pub struct S_{n}; macro_rules! m_{n} {{ () => {{ 12 }} }}").parse().unwrap() }
#[proc_macro]
pub fn fns(i: TokenStream) -> TokenStream { let n = i.to_string(); format!("pub fn f_{n}() -> u32 {{ 11 }}").parse().unwrap() }
#[proc_macro]
pub fn number(_: TokenStream) -> TokenStream { static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); println!("macros may print"); format!("{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) * 0).parse().unwrap() }
#[proc_macro]
pub fn line(i: TokenStream) -> TokenStream { let t = i.into_iter().next().unwrap().span(); format!("({}, {}, {:?}, {})", t.line(), t.column(), t.source_text().unwrap(), t.file().len()).parse().unwrap() }
#[proc_macro]
pub fn env(_: TokenStream) -> TokenStream { format!("{:?}", std::env::var("PM_TEST").unwrap()).parse().unwrap() }
#[proc_macro]
pub fn errors(_: TokenStream) -> TokenStream {
    let n = ["(", ")", "a b)", "[(])"].iter().filter(|t| t.parse::<TokenStream>().is_err()).count();
    let l = ["a", "1 2", " 1", "1 ", "+1", "- 1", "\"x\" ", "1", "'a'"].iter().filter(|t| t.parse::<Literal>().is_err()).count();
    format!("({n}, {l})").parse().unwrap()
}
//@ env
PM_TEST=from outside
//@ main.rs: m
use m::*;
extern "C" { fn putchar(c: i32) -> i32; }
fn p(mut x: u32) { let mut b = [0u8; 12]; let mut i = 0; loop { b[i] = (x % 10) as u8 + 48; i += 1; x /= 10; if x == 0 { break; } } while i > 0 { i -= 1; unsafe { putchar(b[i] as i32); } } unsafe { putchar(32); } }
fn s(t: &[u8]) { for c in t { p(*c as u32); } unsafe { putchar(10); } }
m::items!(one);
m::fns! { two }
const LEN: usize = len!(a b (c d) >= e::f);
fn typed(x: id!(Option<&u8>)) -> m::id!(u32) { match x { id!(Some(_)) => 1, rebuild!(None) => 2 } }
fn generic<T: Copy>(_t: T, x: u32) -> u32 { hygiene!(x) }
macro_rules! through { ($e:expr, $t:ty) => { id!($e * 2) as $t + rebuild!($e * 2) as $t * 10 + trees!($e * 2) as $t * 100 } }
fn main() {
    let x = 5u32;
    p(id!(x + 1)); p(id! { { let z = x << 2; z >> 1 } }); p(LEN as u32);
    p(rebuild!({ let mut v = [1u32, 2, 3]; v[0] <<= 4; v[1] >>= 1; let r = &&v; let c = |a: u32| -> u32 { a | r[0] ^ 1 & 3 }; if v[2] != 3 || !(v[0] >= 2 && v[1] <= 9) { 0 } else { c(v.iter().map(|x| *x).sum::<u32>()) + [0; 3].len() as u32 } }));
    p(text!({ let t = ("a\tb", 'x', b'y', 0x1F, 1.5e0, '\''); 'out: loop { if t.0.len() == 3 { break 'out t.3 as u32 + t.2 as u32 } } }));
    let l = m::lits!(); s(l.2.as_bytes()); s(l.4); s(l.10.as_bytes()); p(l.0 as u32 + l.5 as u32 + l.8 + (l.3 as u32)); p((l.1 + 6) as u32 + (l.9 + 8) as u32 + (l.6 as f32 + l.7) as u32);
    p(hygiene!(x)); p(generic(1u8, 2) + generic("a", 3));
    fresh!(x); p(y_x); p(brand_new_x);
    p(typed(None)); p(typed(Some(&1)));
    p(through!(1 + 2, u32));
    p(f_one() + f_two() + number!() + number!()); let _ = S_one; p(m_one!());
    { items!(three); p(f_three()); }
    let a = m::line!(abc); p(a.0); p(a.1); s(a.2.as_bytes()); p((a.3 > 0) as u32);
    s(m::env!().as_bytes());
    let e = errors!(); p(e.0); p(e.1);
    unsafe { putchar(10); }
}
