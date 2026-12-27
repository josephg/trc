// The `>` of a `>=` or `>>=` ends the arguments of a type, wherever an `=` may follow one.
#![allow(unused)]
use std::fmt::Debug;
const A: Option<u8>=Some(1);
const B: Option<Option<u8>>=Some(Some(2));
static C: Option<u8>=Some(3);
static D: Option<Option<u8>>=None;
static mut E: Vec<u8>=Vec::new();
struct P<T=Option<u8>>(T);
struct Q<T: Into<Option<u8>>=Option<u8>, U=u8>(T, U);
struct R<const N: usize=3>;
enum M<T: From<u8>=u16> { X(T) }
type F<T>=Option<T>;
type G<T: Clone>=Option<Option<T>>;
type H<'a, T: Into<Option<u8>>>=&'a T;
trait Tr { type X<T>: Debug; const K: Option<u8>=None; const L: Option<Option<u8>>=None; fn f(&self) -> u8 { 1 } }
impl Tr for u8 { type X<T>=Option<u8>; const K: Option<u8>=Some(4); }
impl P<u8> { const N: Option<u8>=Some(5); const O: Option<Option<u8>>=Some(None); }
trait Un<T=Option<u8>> { fn g(&self) -> u8 { 6 } }
impl Un for u8 {}
fn it(x: impl Iterator<Item=Option<u8>>) -> usize { x.count() }
fn main() {
    println!("{} {}", without_equals::f(None), without_equals::g(Some(Some(9))));
    let x = Some(5u8);
    let x = x.as_ref();
    let Some(y): Option<&u8>=x else { panic!() };
    let Some(Some(z)): Option<Option<&u8>>=Some(x) else { return };
    let a: Option<u8>=Some(*y);
    let b: Vec<Option<u8>>=vec![a];
    let mut c: Vec<Vec<Option<u8>>>=vec![b.clone()];
    let (d, e): (u8, Option<u8>)=(1, None);
    let f: Option<fn(u8) -> Option<u8>>=None;
    let g: &dyn Iterator<Item=Option<u8>>=&b.clone().into_iter();
    let h: Box<dyn Fn(u8) -> Option<u8>>=Box::new(|x| Some(x));
    static S: Option<u8>=Some(7);
    const T: Option<Option<u8>>=Some(S_);
    const S_: Option<u8>=Some(8);
    type Local<X>=Option<X>;
    let i: Local<Local<u8>>=T;
    let k = b.iter().map(|x: &Option<u8>| x.is_some()).count();
    let l = if let Some::<Option<u8>>(m)=Some(a) { m } else { None };
    let mut n = None::<u8>; n=Some(1);
    for q in Vec::<Option<u8>>::new() {}
    while let Some::<u8>(r)=n { n = None; }
    let o = |x: Option<u8>| -> Option<u8> { x };
    let p = 5 >= 4 && 8 >> 1 == 4; let mut w = 16; w >>= 2;
    let r: <u8 as Tr>::X<u8>=None;
    let t: Option<<Vec<u8> as IntoIterator>::Item>=None;
    let _: Option<u8>=None;
    println!("{A:?} {B:?} {C:?} {D:?} {} {z} {a:?} {b:?} {c:?} {d} {e:?} {i:?} {k} {l:?} {w} {p} {:?} {:?} {r:?} {t:?}", h(1).is_some(), <u8 as Tr>::K, P::<u8>::N);
    println!("{} {} {:?} {:?}", 1u8.g(), it([a].into_iter()), <u8 as Tr>::L, P::<u8>::O);
    let _ = (o(None), f.is_none(), S, n, R::<3>);
}
// The last `=` of the program is before these.
mod without_equals {
    pub fn f(x: Option<&u8>) -> u8 { let Some(y): Option<&u8>=x else { return 0 }; *y }
    pub fn g(x: Option<Option<u8>>) -> u8 { let Some(Some(y)): Option<Option<u8>>=x else { return 1 }; y }
}
