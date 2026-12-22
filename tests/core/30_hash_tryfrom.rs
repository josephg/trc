// What a `Hasher` is given: the same calls with the same bytes as with the real library. TryFrom and TryInto.
use std::convert::{Infallible, TryFrom, TryInto};
use std::hash::{BuildHasher, BuildHasherDefault, Hash, Hasher};
extern "C" { fn putchar(c: i32) -> i32; }
fn pc(c: u8) { unsafe { putchar(c as i32); } }
fn num(n: u64) { if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); }
struct Show;
impl Hasher for Show { fn finish(&self) -> u64 { 7 } fn write(&mut self, b: &[u8]) { pc(b'<'); for x in b { num(*x as u64); pc(b' '); } pc(b'>'); } }
#[derive(Default)] struct Fnv(u64);
impl Hasher for Fnv { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { for x in b { self.0 = (self.0 ^ *x as u64).wrapping_mul(0x100000001b3); } } fn write_u32(&mut self, i: u32) { self.0 += i as u64; } }
fn h<T: Hash>(t: T) { t.hash(&mut Show); pc(b'\n'); }
#[derive(Hash)] struct S<'a> { a: u8, b: i16, c: &'a str, d: (char, bool), e: &'a [u16] }
#[derive(Hash)] enum E { A, B(u32), C { x: u8 } }
#[derive(Hash)] #[repr(u8)] enum R { A = 3, B = 200 }
#[derive(Hash)] #[repr(i16)] enum Q { A = -3, B(u8) = 5 }
#[derive(Hash)] enum One { X(u8) }
#[derive(Hash)] struct U;
#[derive(Hash)] struct G<T>(T, Option<T>);
#[derive(Clone, Copy)] struct Even(u32);
impl TryFrom<u32> for Even { type Error = (); fn try_from(x: u32) -> Result<Even, ()> { if x % 2 == 0 { Ok(Even(x)) } else { Err(()) } } }
macro_rules! tries { ($($s:ident: $($v:expr)*;)*) => { $( { let l = [$($v),*]; for v in l.iter() { let v = *v; tries!(@ v u8 i8 u16 i16 u32 i32 u64 i64 u128 i128 usize isize); pc(b'\n'); } } )* };
    (@ $v:ident $($d:ident)*) => { $( match $d::try_from($v) { Ok(x) => { num(x as u64); pc(b' ') } Err(_) => pc(b'!') } )* } }
fn gen<T: TryInto<u8>>(t: T) -> u8 { match t.try_into() { Ok(x) => x, Err(_) => 99 } }
fn sum(a: u64, b: i64) -> Result<u32, std::num::TryFromIntError> { let x: u32 = a.try_into()?; let y = u32::try_from(b)?; Ok(x + y) }
fn main() {
    h(1u8); h(-2i8); h(3u16); h(4i32); h(5u64); h(6u128); h(-7i128); h(true); h('x'); h("ab"); h(()); h(&&9u16);
    h(&[1u16, 2][..]); h(&["a", "b"][..]); h((1u8, 2u16, 'c')); h(S { a: 1, b: 2, c: "z", d: ('y', false), e: &[3, 4] });
    h(E::A); h(E::B(5)); h(E::C { x: 6 }); h(R::A); h(R::B); h(Q::A); h(Q::B(1)); h(One::X(4)); h(U); h(G(1u8, None)); h(G("q", Some("r"))); h(std::cmp::Ordering::Less);
    let mut s = Show; { let r = &mut s; r.write_i16(-1); Hasher::write_u8(&mut &mut *r, 3); } num(s.finish()); pc(b'\n');
    let b: BuildHasherDefault<Fnv> = Default::default(); num(b.hash_one("hello")); pc(b' '); num(b.hash_one(5i32)); pc(b' '); num(b.hash_one((1u8, 'a'))); pc(b'\n');
    tries! { u8: 0u8 200; i8: -1i8 127; u16: 255u16 65535; i16: -200i16 300; u32: 70000u32 u32::MAX; i32: -5i32 40000; u64: 1u64 u64::MAX; i64: i64::MIN 77; u128: 1u128 5 0x400000000000000000 u128::MAX; i128: -1i128 9 i128::MAX; usize: 3usize; isize: -3isize 5; }
    num(gen(3i32) as u64); num(gen(300u16) as u64); num(gen(true) as u64); num(gen(5u8) as u64); num(gen('é') as u64); num(gen('字') as u64); pc(b'\n');
    num(sum(3, 4).unwrap_or(0) as u64); num(sum(3, -4).is_err() as u64); num(sum(1 << 40, 4).is_err() as u64);
    let e: Result<Even, _> = 5.try_into(); num(e.is_err() as u64); num(Even::try_from(8).unwrap_or(Even(1)).0 as u64);
    num(char::try_from(0x41u32).unwrap_or('?') as u64); num(char::try_from(0xD800u32).is_err() as u64); num(char::try_from(65u8).unwrap_or('?') as u64);
    let i: Result<u32, Infallible> = u32::try_from(5u8 as u32); match i { Ok(x) => num(x as u64), Err(e) => match e {} } pc(b'\n');
    let s = [1u8, 2, 3, 4, 5]; let a: Result<[u8; 4], _> = s[..4].try_into(); num(match a { Ok(a) => a[3] as u64, Err(_) => 0 }); num(<[u8; 4]>::try_from(&s[..]).is_err() as u64);
    let b: &[u8; 2] = (&s[3..]).try_into().unwrap(); num(b[1] as u64); let mut m = [7u32, 8, 9]; { let r: &mut [u32; 2] = (&mut m[1..]).try_into().unwrap(); r[0] = 1; } num(m[1] as u64); h([1u16, 2]); h([(1u8, 'a')]);
}
