// Attributes that mean nothing here, in all places where they may stand.
#![allow(dead_code, unused)]
#![warn(missing_docs)]
#![forbid(non_ascii_idents)]
#![crate_type = "bin"]
#![crate_name = "attributes"]
#![recursion_limit = "256"]
#![type_length_limit = "1000000"]
#![doc(html_root_url = "https://example.com")]
#![cfg_attr(all(), allow(unused_mut), deny(unused_must_use))]
extern crate core;
extern crate std;
#[macro_use]
extern crate alloc;
extern crate self as me;

extern "C" { #[allow(clashing_extern_declarations)] fn putchar(c: i32) -> i32; }
fn put(n: u64) { if n > 9 { put(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn say(n: u64) { put(n); unsafe { putchar(10); } }

#[deprecated(since = "1.0", note = "do not")]
#[non_exhaustive]
#[derive(Clone, Copy)]
#[must_use = "it is a point"]
pub struct Point { #[doc(hidden)] #[deprecated] x: u64, #[cfg(any())] z: u64, /** y */ y: u64 }

#[automatically_derived]
#[allow(clippy::all)]
#[rustfmt::skip]
impl Point {
    #![allow(unused_variables)]
    #[inline(always)] #[cold] #[track_caller] #[rustfmt::skip]
    fn sum(#[allow(unused_mut)] mut self, #[cfg(any())] gone: u8, #[allow(unused)] n: u64, #[cfg(any())] last: Gone) -> u64 { self.x += n; self.x + self.y }
    #[deprecated]
    const ONE: u64 = 1;
}

#[non_exhaustive]
enum E { #[non_exhaustive] A { #[allow(unused)] a: u64 }, #[cfg(any())] B, #[deprecated] C(#[allow(unused)] u64), D }

#[diagnostic::on_unimplemented(message = "no")]
trait Tr<#[allow(unused)] T> { #[must_use] fn f(&self, #[allow(unused)] t: T) -> u64; #[allow(unused)] type X; }
impl<#[allow(unused)] 'a, #[cfg(any())] Gone: Nothing, #[allow(unused)] T> Tr<&'a T> for Point { #[inline(never)] fn f(&self, _: &'a T) -> u64 { self.x } #[allow(unused)] type X = u8; }
fn generic<#[cfg(any())] U: Clone<V, W>, #[allow(unused)] T: Tr<u8>, V: Copy, #[cfg(any())] Last>(v: V) -> V { v }
fn generic2<#[cfg(any())] U, T: Clone, #[cfg(all())] V: Copy>(t: T, v: V) -> V { let _t = t.clone(); v }

#[target_feature(enable = "neon")]
#[cfg(any())]
fn off() { nothing }
#[test]
fn a_test() { nothing(of, this).exists() }

fn takes(a: u64, b: u64) -> u64 { a * 10 + b }

macro_rules! with { ($(#[$m:meta])* $v:vis fn $n:ident $e:expr) => { $(#[$m])* $v fn $n() -> u64 { $e } } }
with! { #[inline] #[doc = "text"] /// more
    #[allow(unused)] pub fn made #[allow(unused)] 77 }
macro_rules! any { ($(#[$($t:tt)*])*) => { $(#[$($t)*])* const ANY: u64 = 5; } }
any! { #[allow(dead_code)] #[cfg_attr(any(), nothing)] }

#[expect(unused)]
mod inner { #![allow(unused)] #![warn(clippy::pedantic)] #[allow(unused)] pub(super) use super::say as speak; #[warn(unused)] pub static S: u64 = 3; }

#[allow(unreachable_code)]
fn main() {
    #![allow(unused_variables)]
    #[allow(deprecated)]
    let p = Point { #[allow(unused)] x: 1, #[cfg(any())] z: 9, #[cfg(all())] y: 2 };
    say(p.sum(#[cfg(any())] 7, #[allow(unused)] 4));
    let Point { #[allow(unused)] x, #[cfg(any())] w, #[cfg(all())] y } = p;
    say(x + y);
    let a = [#[cfg(any())] 1, #[cfg(all())] 20, #[allow(unused)] 30, #[cfg(any())] (2 + 2)];
    say(a.len() as u64 + a[0]);
    let t = (10, #[cfg(any())] 11, #[cfg(all())] 12u64);
    say(t.1);
    say(takes(#[cfg(any())] 1, 2, #[cfg(any())] f::<u8, u8>(3, 4), 3, #[cfg(any())] 5));
    let f = |#[allow(unused)] a: u64, #[cfg(any())] b, #[allow(unused_mut)] mut c: u64| { c += a; c };
    say(f(3, #[allow(unused)] 4));
    #[allow(unused)] { say(1); }
    #[allow(unused)] if x == 1 { say(2); } else { say(3); }
    #[allow(unused)] for i in 0..2 { #[allow(unused)] say(i); }
    match (E::A { a: 5 }) {
        #![allow(unused)]
        #[allow(unused)] E::A { #[allow(unused)] a, .. } => say(a),
        #[cfg(any())] E::B => say(0),
        #[cold] _ => say(9),
    }
    say(E::C.call1(6));
    say(generic2(1u8, 8));
    say(made() + ANY);
    inner::speak(inner::S);
    me::say(<Point as Tr<&u8>>::f(&p, &1));
    let r = { #[allow(unused)] say(12); #[allow(unused)] 13 };
    say(r);
    let g: fn(#[allow(unused)] u64, b: u64) -> u64 = takes;
    say(g(1, 1));
    say(Point::ONE);
}
trait Call1 { fn call1(self, x: u64) -> u64; }
impl<F: Fn(u64) -> E> Call1 for F { fn call1(self, #[allow(unused)] x: u64) -> u64 { match self(x) { E::C(x) => x, _ => 0 } } }
