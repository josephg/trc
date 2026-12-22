// Values around niches: options of references, fns, bools, chars, enums, arrays, cells; in constants, statics, patterns, by `ref mut`, by transmute.
#![allow(warnings)]
use std::cell::{Cell, UnsafeCell};
use std::mem::{align_of, size_of, transmute, ManuallyDrop, MaybeUninit};
use std::ptr::NonNull;
extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: u64) { if n >= 10 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: u64) { num(n); unsafe { putchar(32); } }
fn nl() { unsafe { putchar(10); } }
#[repr(transparent)] struct Tr(bool);
enum V { A(bool, u32), B(u16), C }
enum N {}
#[repr(u8)] enum R { A(bool), B }
enum One { A }
enum Two { A = 5 }
#[repr(C)] struct Rc { a: u8, b: u32, c: u8 }
struct Rr { a: u8, b: u32, c: u8 }
struct G<T> { a: u8, t: T, b: u8 }
enum Big { A(u8, u8), B(&'static u8), C(u16), D }
static X: [u8; 3] = [7, 8, 9];
fn f() -> u64 { 41 }
fn f2() -> u64 { 42 }
const NONE: Option<&u8> = None;
const SOME: Option<&u8> = Some(&77);
const FS: [Option<fn() -> u64>; 3] = [Some(f), None, Some(f2)];
static ST: [Option<&u8>; 4] = [None, Some(&X[1]), SOME, NONE];
static NEST: Option<Option<&[u8]>> = Some(Some(&[1, 2, 3]));
static NEST0: Option<Option<&[u8]>> = Some(None);
static NEST1: Option<Option<&[u8]>> = None;
const BIG: [Big; 4] = [Big::A(1, 2), Big::B(&3), Big::C(4), Big::D];
const T: (Option<bool>, Option<char>, Option<Option<bool>>) = (Some(true), None, Some(None));
const fn pick(o: Option<&'static u8>, d: u8) -> u8 { match o { Some(x) => *x, None => d } }
const P1: u8 = pick(SOME, 1); const P2: u8 = pick(None, 2);
const fn is(o: &Option<fn() -> u64>) -> bool { if let Some(_) = o { true } else { false } }
const Q: [bool; 2] = [is(&FS[0]), is(&FS[1])];
fn big(b: &Big) -> u64 { match b { Big::A(x, y) => *x as u64 * 10 + *y as u64, Big::B(r) => 100 + **r as u64, Big::C(x) => 200 + *x as u64, Big::D => 300 } }
#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)] enum E { A(bool), B, C(bool), D }
const EB: E = E::B; const EA: E = E::A(true);
fn e(x: E) -> u64 { match x { EA => 1, EB => 2, E::A(_) => 3, E::C(true) => 4, E::C(_) => 5, E::D => 6 } }
fn nested(x: Option<Option<Option<char>>>) -> u64 { match x { None => 0, Some(None) => 1, Some(Some(None)) => 2, Some(Some(Some(c))) => c as u64 } }
struct D(&'static u8, u64);
impl Drop for D { fn drop(&mut self) { p(1000 + self.1); } }
enum Dr { X(D), Y(u8), Z }
fn through(o: &mut Option<bool>) { if let Some(ref mut b) = *o { *b = !*b; } match o { Some(b) => p(*b as u64), None => p(9) } }
fn main() {
    let s = [size_of::<Option<[bool; 2]>>(), size_of::<Option<[&u8; 2]>>(), size_of::<Option<[bool; 0]>>(), size_of::<Option<Cell<bool>>>(), size_of::<Option<UnsafeCell<&u8>>>(), size_of::<Option<MaybeUninit<bool>>>(),
        size_of::<Option<ManuallyDrop<bool>>>(), size_of::<Option<Tr>>(), size_of::<Option<V>>(), size_of::<Result<u32, N>>(), size_of::<Option<(u32, N)>>(), size_of::<Option<R>>(), size_of::<Option<Option<R>>>(),
        size_of::<Option<*const [u8]>>(), size_of::<Option<(u8, i128, bool)>>(), size_of::<Option<std::cmp::Ordering>>(), size_of::<Option<Option<Option<char>>>>(), size_of::<Option<(char, u8)>>(), size_of::<One>(), size_of::<Two>(), size_of::<Big>(), size_of::<N>(),
        size_of::<Rc>(), size_of::<Rr>(), size_of::<G<u32>>(), size_of::<G<u8>>(), size_of::<(u8, u32, u8)>(), align_of::<Option<i128>>(), size_of::<Option<Option<i128>>>(), size_of::<Option<NonNull<u8>>>(), size_of::<Option<&str>>(), size_of::<Option<fn()>>(), size_of::<Option<extern "C" fn()>>()];
    for x in s.iter() { p(*x as u64); } nl();
    for x in ST.iter() { match x { Some(y) => p(**y as u64), None => p(0) } } p(P1 as u64); p(P2 as u64); p(Q[0] as u64); p(Q[1] as u64);
    for x in FS.iter() { match x { Some(g) => p(g()), None => p(0) } }
    match (NEST, NEST0, NEST1) { (Some(Some(l)), Some(None), None) => p(l.len() as u64), _ => p(99) } nl();
    for x in BIG.iter() { p(big(x)); } nl();
    match T { (Some(true), None, Some(None)) => p(1), _ => p(0) }
    let mut l = [E::A(true), E::B, E::A(false), E::C(true), E::C(false), E::D];
    for x in l.iter() { p(e(*x)); for y in l.iter() { p((x == y) as u64 + 2 * (x < y) as u64); } } nl();
    p(nested(None)); p(nested(Some(None))); p(nested(Some(Some(None)))); p(nested(Some(Some(Some('\u{10ffff}'))))); p(nested(Some(Some(Some('\0'))))); nl();
    // What `ref mut` changes is seen by the next look, also of the scalar that tells the variant.
    let mut o = Some(true); through(&mut o); through(&mut o); o = None; through(&mut o);
    let mut b = Big::B(&X[0]); if let Big::B(ref mut r) = b { *r = &X[2]; } p(big(&b)); b = Big::D; p(big(&b)); b = Big::A(3, 4); p(big(&b));
    let mut m = Some(Some(true)); if let Some(ref mut i) = m { *i = None; } p(match m { None => 0, Some(None) => 1, Some(Some(_)) => 2 }); if let Some(i) = &mut m { *i = Some(false); } p(match m { None => 0, Some(None) => 1, Some(Some(_)) => 2 }); nl();
    // By bits.
    unsafe {
        let r = &X[1];
        let u: usize = transmute(Some(r)); p((u == r as *const u8 as usize) as u64); let z: usize = transmute(None::<&u8>); p(z as u64);
        let o: Option<&u8> = transmute(r as *const u8); p(*o.unwrap() as u64); let o: Option<&u8> = transmute(0usize); p(o.is_none() as u64);
        let g: Option<fn() -> u64> = transmute(f as fn() -> u64); p(g.unwrap()()); let g: Option<extern "C" fn()> = transmute(0usize); p(g.is_none() as u64);
        let a: [u8; 1] = transmute(Some(true)); p(a[0] as u64); let a: u8 = transmute(None::<bool>); p(a as u64); let a: u32 = transmute(None::<char>); p(a as u64); let a: u8 = transmute(Some(None::<bool>)); p(a as u64); let a: u8 = transmute(None::<Option<bool>>); p(a as u64);
        let p2 = (&o as *const Option<&u8>) as *const usize; p(*p2 as u64); let mut w = 0usize; *((&mut w) as *mut usize as *mut Option<&u8>) = Some(r); p((w == r as *const u8 as usize) as u64);
        let n: Option<NonNull<u8>> = NonNull::new(0 as *mut u8); p(n.is_none() as u64); p(NonNull::new(&X[0] as *const u8 as *mut u8).is_some() as u64);
    } nl();
    // Drops.
    { let a = Some(D(&X[0], 1)); let b: Option<D> = None; let c = Dr::X(D(&X[0], 2)); let d = Dr::Y(3); let e = Dr::Z; let g = [Some(D(&1, 3)), None]; if let Some(x) = a { p(x.1); } p(5); } nl();
    let r: Result<u8, N> = Ok(6); match r { Ok(x) => p(x as u64), Err(n) => match n {} } p(One::A as u64); p(Two::A as u64); let c = Some(Cell::new(true)); if let Some(c) = &c { c.set(false); p(c.get() as u64); } p(c.is_some() as u64); nl();
    let k = 5u8; let mut h = Some(&k); let mut g = || { if let Some(x) = h { p(*x as u64); h = None; } else { p(0); } }; g(); g(); p(h.is_none() as u64); nl();
}
