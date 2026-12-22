// No reference and no fn is ever at 0: else `Some` of it would be `None`.
#![allow(warnings)]
use std::ptr::NonNull;
extern "C" { fn putchar(c: i32) -> i32; }
fn b(x: bool) { unsafe { putchar(48 + x as i32); } }
struct U; static S: U = U; const C: &U = &U; struct H { u: U, a: u8 } struct Z<T>(T, [u64; 0]);
fn f() {} extern "C" fn cf() {}
fn o<T>(x: &T) -> bool { Some(x).is_some() } fn os(x: &str) -> bool { Some(x).is_some() } fn ol<T>(x: &[T]) -> bool { Some(x).is_some() } fn m<T>(x: &mut T) -> bool { Some(x).is_some() } fn mk<T>(t: T) -> bool { let x = &t; some(x).is_some() } #[inline(never)] fn some<T>(t: T) -> Option<T> { Some(t) }
static E: [u8; 0] = []; const F: fn() = f; static OF: Option<fn()> = Some(f); static OC: Option<extern "C" fn()> = Some(cf); static OU: Option<&U> = Some(&S); const OE: Option<&[u64]> = Some(&[]); static OS: Option<&str> = Some(""); static OM: Option<&(U, [u8; 0])> = Some(&(U, []));
struct It<T>(T); impl<T> It<T> { const K: Option<&'static [u16]> = Some(&[]); fn k(&self) -> bool { Self::K.is_some() && Some(self).is_some() } }
fn main() {
    let u = U; b(o(&u)); b(o(&S)); b(o(C)); b(o(&U)); let h = H { u: U, a: 1 }; b(o(&h.u)); b(o(&())); b(o(&[(); 3])); b(mk(U)); b(mk(())); b(mk(Z(U, []))); b(m(&mut ())); b(m(&mut [0u8; 0]));
    let e: &[u8] = &[]; b(ol(e)); b(o(&E)); b(ol(&E[..])); b(os("")); b(ol("".as_bytes())); b(ol(&e[0..])); let l = [1u32, 2]; b(ol(&l[2..])); b(ol(&l[1..1]));
    b(some(f).is_some()); b(some(F).is_some()); b(some(cf as extern "C" fn()).is_some()); let c = || 1; b(o(&c)); let g: fn() -> i32 = c; b(some(g).is_some()); b(some(main as fn()).is_some());
    let v = [U, U]; for x in v.iter() { b(o(x)); } for x in [[0u8; 0]; 2].iter() { b(o(x)); } let mut i = v.iter(); b(i.next().is_some()); b(i.next().is_some()); b(i.next().is_none());
    b(OF.is_some()); b(OC.is_some()); b(OU.is_some()); b(OE.is_some()); b(OS.is_some()); b(OM.is_some()); b(It(()).k()); b(It(1u8).k());
    b(NonNull::<u64>::dangling().as_ptr() as usize != 0); b(Some(NonNull::<U>::dangling()).is_some());
}
