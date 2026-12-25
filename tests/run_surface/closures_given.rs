// Closures of real crates (sqlparser, toml-span, zerovec, wasmi_core, rustix, rayon, bit-vec, pyo3): each is valid, and was rejected once.
#![allow(warnings)]
mod sql {
pub struct Parser<'a> { d: &'a str }
pub struct Arg { n: String }
impl<'a> Parser<'a> {
    fn ident(&mut self) -> Result<String, u8> { Ok(self.d.to_string()) }
    fn comma<T, F>(&mut self, mut f: F, _end: u8) -> Result<Vec<T>, u8> where F: FnMut(&mut Parser<'a>) -> Result<T, u8> { Ok(vec![f(self)?]) }
    pub fn go(&mut self) -> Result<(String, Vec<Arg>), u8> {
        let name = self.ident()?;
        let p = |parser: &mut Parser| -> Result<Arg, u8> { let n = parser.ident()?; Ok(Arg { n }) };
        let args = self.comma(p, 1)?;
        Ok((name, args))
    }
}
pub fn main() { let mut p = Parser { d: "a" }; println!("{}", p.go().unwrap().1[0].n); }
}
mod toml {
use std::collections::BTreeMap;
pub enum In<'de> { Table(BTreeMap<String, Value<'de>>), Array(Vec<Value<'de>>), S(&'de str) }
pub struct Value<'de> { value: Option<In<'de>> }
fn index(s: &str) -> Option<usize> { s.parse().ok() }
impl<'de> Value<'de> {
    pub fn pointer_mut(&mut self, pointer: &'de str) -> Option<&mut Self> {
        pointer.split('/').skip(1).try_fold(self, |target, token| {
            (match &mut target.value {
                Some(In::Table(tab)) => tab.get_mut(token),
                Some(In::Array(list)) => index(token).and_then(|x| list.get_mut(x)),
                _ => None,
            }).filter(|v| v.value.is_some())
        })
    }
}
pub fn main() { let mut v = Value { value: Some(In::Array(vec![Value { value: Some(In::S("x")) }])) }; if let Some(In::S(x)) = &v.pointer_mut("/0").unwrap().value { println!("{x}"); } }
}
mod zv {
pub trait Enc { fn sl<R>(&self, cb: impl FnOnce(&[&[u8]]) -> R) -> R;
  fn w(&self, mut dst: &mut [u8]) { self.sl(move |slices| { for slice in slices { dst[..slice.len()].copy_from_slice(slice); dst = &mut dst[slice.len()..]; } }); } }
impl Enc for u8 { fn sl<R>(&self, cb: impl FnOnce(&[&[u8]]) -> R) -> R { cb(&[&[*self], &[2]]) } }
pub fn main() { let mut b = [0; 2]; 7u8.w(&mut b); println!("{b:?}"); }
}
mod wasmi {
pub struct B(&'static mut [u8]);
pub struct M(B);
fn mk(b: &'static mut [u8], _n: usize) -> Result<B, u8> { Ok(B(b)) }
impl M { pub fn new_static(_l: &mut String, buffer: &'static mut [u8]) -> Result<Self, u8> { Self::new_impl(_l, |n| mk(buffer, n)) }
 fn new_impl(_l: &mut String, f: impl FnOnce(usize) -> Result<B, u8>) -> Result<Self, u8> { Ok(M(f(1)?)) } }
pub fn main() { println!("{}", M::new_static(&mut String::new(), Box::leak(Box::new([1, 2]))).ok().unwrap().0.0.len()); }
}
mod rustix {
pub trait Arg { fn with<T, F>(self, f: F) -> Result<T, u8> where Self: Sized, F: FnOnce(&str) -> Result<T, u8>; }
impl Arg for &str { fn with<T, F>(self, f: F) -> Result<T, u8> where Self: Sized, F: FnOnce(&str) -> Result<T, u8> { f(self) } }
pub fn raw<P: Arg>(path: P, buf: &mut [u8]) -> Result<(&mut [u8], &mut [u8]), u8> { path.with(|p| raw2(p, buf)) }
fn raw2<'a>(p: &str, buf: &'a mut [u8]) -> Result<(&'a mut [u8], &'a mut [u8]), u8> { Ok(buf.split_at_mut(p.len())) }
pub fn main() { println!("{:?}", raw("a", &mut [1, 2, 3]).unwrap()); }
}
mod ray {
trait Folder<T>: Sized { fn consume_iter<I>(self, i: I) -> Self where I: IntoIterator<Item = T>; }
struct FF<'f, T, P> { found: &'f bool, op: &'f P, item: Option<T> }
impl<'f, T, P> Folder<T> for FF<'f, T, P> where P: Fn(&T) -> bool + 'f {
    fn consume_iter<I>(mut self, iter: I) -> Self where I: IntoIterator<Item = T> {
        fn not_full<T>(found: &bool) -> impl Fn(&T) -> bool + '_ { move |_| !*found }
        self.item = iter.into_iter().take_while(not_full(self.found)).find(self.op);
        self
    }
}
pub fn main() { println!("{:?}", FF { found: &false, op: &|x: &u8| *x > 1, item: None }.consume_iter([1u8, 2]).item); }
}
mod mapped {
pub struct Map<V> { slots: Vec<usize>, values: Vec<V> }
impl<V> Map<V> { pub fn get_mut(&mut self, key: usize) -> Option<&mut V> { self.slots.get(key).map(|s| *s).map(move |i| unsafe { self.values.get_unchecked_mut(i) }) } }
pub fn main() { let mut m = Map { slots: vec![1, 0], values: vec!['a', 'b'] }; *m.get_mut(0).unwrap() = 'c'; println!("{:?}", m.values); }
}
mod pyo {
    use std::io::Write;
    pub struct W<'p> { v: Vec<u8>, p: &'p u8 }
    impl<'p> Write for W<'p> { fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.v.extend(b); Ok(b.len()) } fn flush(&mut self) -> std::io::Result<()> { Ok(()) } }
    pub struct B<'p>(pub Vec<u8>, pub &'p u8);
    impl<'p> TryFrom<W<'p>> for B<'p> { type Error = (); fn try_from(w: W<'p>) -> Result<Self, ()> { Ok(B(w.v, w.p)) } }
    // `&mut W<'_>` has as many lifetimes as `&mut dyn Write`, but is another type.
    pub fn made<F>(p: &u8, f: F) -> Result<B<'_>, ()> where F: FnOnce(&mut dyn Write) -> Result<(), ()> {
        let mut w = W { v: vec![], p };
        f(&mut w)?;
        w.try_into()
    }
}
fn main() { sql::main(); assert!(pyo::made(&7, |w| w.write_all(b"ab").map_err(|_| ())).is_ok_and(|b| b.0 == b"ab" && *b.1 == 7)); toml::main(); zv::main(); wasmi::main(); rustix::main(); ray::main(); mapped::main(); }
