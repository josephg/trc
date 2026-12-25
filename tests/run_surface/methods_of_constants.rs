// Methods of constants whose type may need drop, but not their value: they are there for ever, as `mime::TEXT_PLAIN_UTF_8.as_ref()`.
#[derive(Clone, PartialEq)] pub enum Src { Atom(u8, &'static str), Dynamic(String) }
pub enum Par { No, One(usize), Many(Vec<u8>) }
pub struct Mime { s: Src, slash: usize, p: Par }
impl AsRef<str> for Mime { fn as_ref(&self) -> &str { match &self.s { Src::Atom(_, s) => s, Src::Dynamic(s) => s } } }
impl std::ops::Deref for Mime { type Target = usize; fn deref(&self) -> &usize { &self.slash } }
pub const TEXT: Mime = Mime { s: Src::Atom(1, "text"), slash: 4, p: Par::One(3) };
pub mod k { pub const T2: super::Mime = super::TEXT; pub const NONE: Option<String> = None; pub const V: Vec<u8> = Vec::new(); }
fn keep(s: &'static str) -> &'static str { s }
fn main() {
    println!("{} {}", keep(TEXT.as_ref()), keep(k::T2.as_ref()));
    let n: &'static Option<String> = &k::NONE; let m = k::NONE.as_ref(); println!("{} {:?}", n.is_none(), m);
    let s: Option<&'static String> = k::NONE.as_ref(); println!("{s:?}");
    let u: &'static usize = &*TEXT; println!("{u}");
}
