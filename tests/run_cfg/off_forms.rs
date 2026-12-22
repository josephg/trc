// Everything that can be cut out, each followed by something that must stay. Made by tools/skipcheck.py --write.
extern "C" { fn putchar(c: i32) -> i32; }
fn p(n: i32) { unsafe { putchar(48 + n); } }
fn s0() {
    #[cfg(off)] 1; p(1);
    #[cfg(off)] a.b.c(1, 2); p(2);
    #[cfg(off)] f(|a, b| a + b); p(3);
    #[cfg(off)] |a, b| a + b; p(4);
    #[cfg(off)] |a: V<A, B>, c| -> M<A, B> { x }; p(5);
    #[cfg(off)] move |a, b| (a, b); p(6);
    #[cfg(off)] || {}; p(7);
    #[cfg(off)] a::<A, B>(1); p(8);
    #[cfg(off)] V::<A, B>::new(); p(9);
    #[cfg(off)] <V<A, B> as T<C, D>>::f(1); p(0);
    #[cfg(off)] <A>::f(); p(1);
    #[cfg(off)] (a, b).0; p(2);
    #[cfg(off)] [a, b][0]; p(3);
    #[cfg(off)] S { a, b: 1, ..c }; p(4);
    #[cfg(off)] S {}; p(5);
    #[cfg(off)] return |a, b| a; p(6);
    #[cfg(off)] return; p(7);
    #[cfg(off)] break; p(8);
    #[cfg(off)] continue; p(9);
    #[cfg(off)] { a } ; p(0);
    #[cfg(off)] { a }; p(1);
    #[cfg(off)] if a { b } else { c }; p(2);
    #[cfg(off)] if a { b } else if c { d } else { e }; p(3);
    #[cfg(off)] if let Some(x) = y { z }; p(4);
    #[cfg(off)] match x { A { a, b } | C(a, b) => |x, y| x, _ if a < b => { 1 } _ => 2 }; p(5);
    #[cfg(off)] match S { _ => 1 }; p(6);
    #[cfg(off)] match x { _ => 1 }.foo(); p(7);
    #[cfg(off)] if a { b } else { c }.foo(); p(8);
    #[cfg(off)] match x { _ => 1 }?; p(9);
    #[cfg(off)] while a < b { c }; p(0);
    #[cfg(off)] while let Some(x) = y { }; p(1);
    #[cfg(off)] for (a, b) in c..d { e }; p(2);
    #[cfg(off)] for x in 0..n { }; p(3);
    #[cfg(off)] 'a: { break 'a 1 }; p(4);
    #[cfg(off)] unsafe { a }; p(5);
    #[cfg(off)] unsafe { a }.b; p(6);
    #[cfg(off)] a?; p(7);
    #[cfg(off)] a?.b?; p(8);
    #[cfg(off)] -a; p(9);
    #[cfg(off)] !a; p(0);
}
fn s40() {
    #[cfg(off)] &a; p(1);
    #[cfg(off)] &mut a; p(2);
    #[cfg(off)] &&a; p(3);
    #[cfg(off)] m!(a, b, c); p(4);
    #[cfg(off)] m! { a, b }; p(5);
    #[cfg(off)] a::m!(x, y); p(6);
    #[cfg(off)] m! { a }.foo(); p(7);
    #[cfg(off)] m! { a }?; p(8);
    #[cfg(off)] crate::x; p(9);
    #[cfg(off)] self.x; p(0);
    #[cfg(off)] Self::X; p(1);
    #[cfg(off)] Self { a }; p(2);
    #[cfg(off)] super::x(); p(3);
    #[cfg(off)] 'a'; p(4);
    #[cfg(off)] "a, b"; p(5);
    #[cfg(off)] b"a"; p(6);
    #[cfg(off)] b'a'; p(7);
    #[cfg(off)] a.0.1; p(8);
    #[cfg(off)] a.await; p(9);
    #[cfg(off)] async { a }; p(0);
    #[cfg(off)] async move { a }; p(1);
    #[cfg(off)] const { a }; p(2);
    #[cfg(off)] const { 1 }; p(3);
    #[cfg(off)] (|a, b| a)(1, 2); p(4);
    #[cfg(off)] break 'a |a, b| c; p(5);
    #[cfg(off)] f::<{ 1 }, A>(); p(6);
    #[cfg(off)] a::<-1, 2>(); p(7);
    #[cfg(off)] f(a)(b)[c].d::<E, F>(); p(8);
    #[cfg(off)] if (S { a: 1 }).a { }; p(9);
    #[cfg(off)] match (a, b) { (x, y) if let Some(z) = w => 1, _ => 2 }; p(0);
    #[cfg(off)] true; p(1);
    #[cfg(off)] yield_(a); p(2);
    #[cfg(off)] return a..b; p(3);
    #[cfg(off)] &raw const a; p(4);
    #[cfg(off)] unsafe { &raw mut a }; p(5);
    #[cfg(off)] { 1 } - 1; p(6);
    #[cfg(off)] -{ 1 }; p(7);
    #[cfg(off)] if a { } else { } ; p(8);
    #[cfg(off)] loop { }; p(9);
    #[cfg(off)] { }; p(0);
}
fn s80() {
    #[cfg(off)] loop { break |a, b| a }; p(1);
    #[cfg(off)] a.b::<fn(A, B) -> C>(); p(2);
    #[cfg(off)] a::<dyn Fn(A, B) -> C + D>(); p(3);
    #[cfg(off)] a::<T<X = Y>, Z>(); p(4);
    #[cfg(off)] a::<[u8; { N }]>(); p(5);
    #[cfg(off)] a::<'a, B>(); p(6);
    #[cfg(off)] |&(a, b), ref c, mut d, _| e; p(7);
    #[cfg(off)] |A { a, b }: A<X, Y>, [c, d]| e; p(8);
    #[cfg(off)] || -> V<A, B> { c }; p(9);
    #[cfg(off)] ||| a | b; p(0);
    #[cfg(off)] |a| |b, c| d; p(1);
    #[cfg(off)] &|a, b| c; p(2);
    #[cfg(off)] !|a, b| c; p(3);
    #[cfg(off)] x.y(|a| b, |c, d| e).z; p(4);
    #[cfg(off)] if let A | B = c { }; p(5);
    #[cfg(off)] if a == (S {}) { }; p(6);
    #[cfg(off)] while a.b(|x, y| z) { }; p(7);
    #[cfg(off)] for a in b.c(|x, y| { z }) { }; p(8);
    #[cfg(off)] match a { b @ 1..=5 | b @ -1 => {} c => (), }; p(9);
    #[cfg(off)] match a { }; p(0);
    #[cfg(off)] match a { x => {}, }; p(1);
    #[cfg(off)] match a { x => {} }; p(2);
    #[cfg(off)] match a { x => { } y => z, }; p(3);
    #[cfg(off)] match a { &x if y => {} &z => {} }; p(4);
    #[cfg(off)] match a { 'a'..='z' | '0' => 1, _ => 2 }; p(5);
    #[cfg(off)] { a }  p(6);
    #[cfg(off)] { a } p(7);
    #[cfg(off)] if a { b } else { c } p(8);
    #[cfg(off)] if a { b } else if c { d } else { e } p(9);
    #[cfg(off)] if let Some(x) = y { z } p(0);
    #[cfg(off)] match x { A { a, b } | C(a, b) => |x, y| x, _ if a < b => { 1 } _ => 2 } p(1);
    #[cfg(off)] match S { _ => 1 } p(2);
    #[cfg(off)] while a < b { c } p(3);
    #[cfg(off)] while let Some(x) = y { } p(4);
    #[cfg(off)] for (a, b) in c..d { e } p(5);
    #[cfg(off)] for x in 0..n { } p(6);
    #[cfg(off)] 'a: { break 'a 1 } p(7);
    #[cfg(off)] unsafe { a } p(8);
    #[cfg(off)] if (S { a: 1 }).a { } p(9);
    #[cfg(off)] match (a, b) { (x, y) if let Some(z) = w => 1, _ => 2 } p(0);
}
fn s120() {
    #[cfg(off)] unsafe { &raw mut a } p(1);
    #[cfg(off)] loop { } p(2);
    #[cfg(off)] { } p(3);
    #[cfg(off)] loop { break |a, b| a } p(4);
    #[cfg(off)] if let A | B = c { } p(5);
    #[cfg(off)] if a == (S {}) { } p(6);
    #[cfg(off)] while a.b(|x, y| z) { } p(7);
    #[cfg(off)] for a in b.c(|x, y| { z }) { } p(8);
    #[cfg(off)] match a { b @ 1..=5 | b @ -1 => {} c => (), } p(9);
    #[cfg(off)] match a { } p(0);
    #[cfg(off)] match a { x => {}, } p(1);
    #[cfg(off)] match a { x => {} } p(2);
    #[cfg(off)] match a { x => { } y => z, } p(3);
    #[cfg(off)] match a { &x if y => {} &z => {} } p(4);
    #[cfg(off)] match a { 'a'..='z' | '0' => 1, _ => 2 } p(5);
    #[cfg(off)] m! { a, b } p(6);
    #[cfg(off)] a::m! { a } p(7);
    #[cfg(off)] let a; p(8);
    #[cfg(off)] let a = 1; p(9);
    #[cfg(off)] let a: V<A, B> = c; p(0);
    #[cfg(off)] let (a, b) = c; p(1);
    #[cfg(off)] let A { a, b } = c; p(2);
    #[cfg(off)] let Some(x) = y else { return; }; p(3);
    #[cfg(off)] let Some(x) = y else { return }; p(4);
    #[cfg(off)] let a = |b, c| d; p(5);
    #[cfg(off)] let a = { b }; p(6);
    #[cfg(off)] let a = if b { c } else { d }; p(7);
    #[cfg(off)] let a = b < c; p(8);
    #[cfg(off)] let a: [u8; { 3 }] = b; p(9);
    #[cfg(off)] let a = m! { x } ; p(0);
    #[cfg(off)] let a = match b { _ => |x, y| z }; p(1);
    #[cfg(off)] let mut a = b; p(2);
    #[cfg(off)] let &mut a = b; p(3);
    #[cfg(off)] let a: fn(A, B) -> C = d; p(4);
    #[cfg(off)] let a: &dyn Fn(A, B) = d; p(5);
    #[cfg(off)] let _: V<{ 1 }> = a; p(6);
    #[cfg(off)] let a = b as V<A, B>; p(7);
}
fn tails() {
    { p(8); #[cfg(off)] 1 }
    { p(9); #[cfg(off)] a.b.c(1, 2) }
    { p(0); #[cfg(off)] f(|a, b| a + b) }
    { p(1); #[cfg(off)] |a, b| a + b }
    { p(2); #[cfg(off)] |a: V<A, B>, c| -> M<A, B> { x } }
    { p(3); #[cfg(off)] move |a, b| (a, b) }
    { p(4); #[cfg(off)] || {} }
    { p(5); #[cfg(off)] a::<A, B>(1) }
    { p(6); #[cfg(off)] V::<A, B>::new() }
    { p(7); #[cfg(off)] <V<A, B> as T<C, D>>::f(1) }
    { p(8); #[cfg(off)] <A>::f() }
    { p(9); #[cfg(off)] (a, b).0 }
    { p(0); #[cfg(off)] [a, b][0] }
    { p(1); #[cfg(off)] S { a, b: 1, ..c } }
    { p(2); #[cfg(off)] S {} }
    { p(3); #[cfg(off)] return |a, b| a }
    { p(4); #[cfg(off)] return }
    { p(5); #[cfg(off)] break }
    { p(6); #[cfg(off)] continue }
    { p(7); #[cfg(off)] { a }  }
    { p(8); #[cfg(off)] { a } }
    { p(9); #[cfg(off)] if a { b } else { c } }
    { p(0); #[cfg(off)] if a { b } else if c { d } else { e } }
    { p(1); #[cfg(off)] if let Some(x) = y { z } }
    { p(2); #[cfg(off)] match x { A { a, b } | C(a, b) => |x, y| x, _ if a < b => { 1 } _ => 2 } }
    { p(3); #[cfg(off)] match S { _ => 1 } }
    { p(4); #[cfg(off)] match x { _ => 1 }.foo() }
    { p(5); #[cfg(off)] if a { b } else { c }.foo() }
    { p(6); #[cfg(off)] match x { _ => 1 }? }
    { p(7); #[cfg(off)] while a < b { c } }
    { p(8); #[cfg(off)] while let Some(x) = y { } }
    { p(9); #[cfg(off)] for (a, b) in c..d { e } }
    { p(0); #[cfg(off)] for x in 0..n { } }
    { p(1); #[cfg(off)] 'a: { break 'a 1 } }
    { p(2); #[cfg(off)] unsafe { a } }
    { p(3); #[cfg(off)] unsafe { a }.b }
    { p(4); #[cfg(off)] a? }
    { p(5); #[cfg(off)] a?.b? }
    { p(6); #[cfg(off)] -a }
    { p(7); #[cfg(off)] !a }
    { p(8); #[cfg(off)] &a }
    { p(9); #[cfg(off)] &mut a }
    { p(0); #[cfg(off)] &&a }
    { p(1); #[cfg(off)] m!(a, b, c) }
    { p(2); #[cfg(off)] m! { a, b } }
    { p(3); #[cfg(off)] a::m!(x, y) }
    { p(4); #[cfg(off)] m! { a }.foo() }
    { p(5); #[cfg(off)] m! { a }? }
    { p(6); #[cfg(off)] crate::x }
    { p(7); #[cfg(off)] self.x }
    { p(8); #[cfg(off)] Self::X }
    { p(9); #[cfg(off)] Self { a } }
    { p(0); #[cfg(off)] super::x() }
    { p(1); #[cfg(off)] 'a' }
    { p(2); #[cfg(off)] "a, b" }
    { p(3); #[cfg(off)] b"a" }
    { p(4); #[cfg(off)] b'a' }
    { p(5); #[cfg(off)] a.0.1 }
    { p(6); #[cfg(off)] a.await }
    { p(7); #[cfg(off)] async { a } }
    { p(8); #[cfg(off)] async move { a } }
    { p(9); #[cfg(off)] const { a } }
    { p(0); #[cfg(off)] const { 1 } }
    { p(1); #[cfg(off)] (|a, b| a)(1, 2) }
    { p(2); #[cfg(off)] break 'a |a, b| c }
    { p(3); #[cfg(off)] f::<{ 1 }, A>() }
    { p(4); #[cfg(off)] a::<-1, 2>() }
    { p(5); #[cfg(off)] f(a)(b)[c].d::<E, F>() }
    { p(6); #[cfg(off)] if (S { a: 1 }).a { } }
    { p(7); #[cfg(off)] match (a, b) { (x, y) if let Some(z) = w => 1, _ => 2 } }
    { p(8); #[cfg(off)] true }
    { p(9); #[cfg(off)] yield_(a) }
    { p(0); #[cfg(off)] return a..b }
    { p(1); #[cfg(off)] &raw const a }
    { p(2); #[cfg(off)] unsafe { &raw mut a } }
    { p(3); #[cfg(off)] -{ 1 } }
    { p(4); #[cfg(off)] if a { } else { }  }
    { p(5); #[cfg(off)] loop { } }
    { p(6); #[cfg(off)] { } }
    { p(7); #[cfg(off)] loop { break |a, b| a } }
    { p(8); #[cfg(off)] a.b::<fn(A, B) -> C>() }
    { p(9); #[cfg(off)] a::<dyn Fn(A, B) -> C + D>() }
    { p(0); #[cfg(off)] a::<T<X = Y>, Z>() }
    { p(1); #[cfg(off)] a::<[u8; { N }]>() }
    { p(2); #[cfg(off)] a::<'a, B>() }
    { p(3); #[cfg(off)] |&(a, b), ref c, mut d, _| e }
    { p(4); #[cfg(off)] |A { a, b }: A<X, Y>, [c, d]| e }
    { p(5); #[cfg(off)] || -> V<A, B> { c } }
    { p(6); #[cfg(off)] ||| a | b }
    { p(7); #[cfg(off)] |a| |b, c| d }
    { p(8); #[cfg(off)] &|a, b| c }
    { p(9); #[cfg(off)] !|a, b| c }
    { p(0); #[cfg(off)] x.y(|a| b, |c, d| e).z }
    { p(1); #[cfg(off)] if let A | B = c { } }
    { p(2); #[cfg(off)] if a == (S {}) { } }
    { p(3); #[cfg(off)] while a.b(|x, y| z) { } }
    { p(4); #[cfg(off)] for a in b.c(|x, y| { z }) { } }
    { p(5); #[cfg(off)] match a { b @ 1..=5 | b @ -1 => {} c => (), } }
    { p(6); #[cfg(off)] match a { } }
    { p(7); #[cfg(off)] match a { x => {}, } }
    { p(8); #[cfg(off)] match a { x => {} } }
    { p(9); #[cfg(off)] match a { x => { } y => z, } }
    { p(0); #[cfg(off)] match a { &x if y => {} &z => {} } }
    { p(1); #[cfg(off)] match a { 'a'..='z' | '0' => 1, _ => 2 } }
}
fn inner() {
    #[cfg(off)] fn f() {} p(2);
    #[cfg(off)] fn f<A, B>(a: A, b: B) -> V<A, B> where A: T<B>, { a } p(3);
    #[cfg(off)] fn f() where V<{ 1 }>: T { } p(4);
    #[cfg(off)] fn f(a: V<{ 1 }>) -> V<{ N > 1 }> { a } p(5);
    #[cfg(off)] fn f<const N: usize>() -> [u8; { N }] { [0; N] } p(6);
    #[cfg(off)] const fn f() {} p(7);
    #[cfg(off)] unsafe fn f() {} p(8);
    #[cfg(off)] extern "C" fn f() {} p(9);
    #[cfg(off)] unsafe extern "C" fn f() {} p(0);
    #[cfg(off)] const unsafe extern "C" fn f() {} p(1);
    #[cfg(off)] async fn f() {} p(2);
    #[cfg(off)] pub fn f() {} p(3);
    #[cfg(off)] pub(crate) fn f() {} p(4);
    #[cfg(off)] pub(in crate::a) fn f() {} p(5);
    #[cfg(off)] struct S; p(6);
    #[cfg(off)] struct S {} p(7);
    #[cfg(off)] struct S { a: V<A, B>, b: fn(A, B) -> C } p(8);
    #[cfg(off)] struct S(A, V<A, B>); p(9);
    #[cfg(off)] struct S<T>(T) where T: X<{ 1 }>; p(0);
    #[cfg(off)] struct S<const N: usize = { 1 }>; p(1);
    #[cfg(off)] struct S<T = V<{ 1 }>>(T); p(2);
    #[cfg(off)] struct S<T>(T) where T: X, T: Y<{ 2 }>; p(3);
    #[cfg(off)] struct S<T> where T: X, { a: T } p(4);
    #[cfg(off)] enum E {} p(5);
    #[cfg(off)] enum E { A, B(u8, V<A, B>), C { a: u8 }, D = 5 } p(6);
    #[cfg(off)] enum E<T> where T: X, { A(T) } p(7);
    #[cfg(off)] union U { a: u8, b: i8 } p(8);
    #[cfg(off)] pub union U { a: u8 } p(9);
    #[cfg(off)] impl A {} p(0);
    #[cfg(off)] impl<T> A<T> { fn f() {} } p(1);
    #[cfg(off)] impl A<{ 1 }> { fn f() {} } p(2);
    #[cfg(off)] impl A<{ 1 }> for B<{ 2 }> {} p(3);
    #[cfg(off)] impl<T, const N: usize> A<T, { N }> for [T; { N }] where T: X<{ 3 }>, { } p(4);
    #[cfg(off)] unsafe impl A for B {} p(5);
    #[cfg(off)] impl !A for B {} p(6);
    #[cfg(off)] impl A for [u8; { 3 }] {} p(7);
    #[cfg(off)] impl A for fn(B, C) -> D {} p(8);
    #[cfg(off)] impl<T: Fn(A) -> B> C for T {} p(9);
    #[cfg(off)] trait A {} p(0);
    #[cfg(off)] pub trait A: B + C<{ 1 }> where D: E, { fn f(); const X: u8 = 1; type T; } p(1);
    #[cfg(off)] unsafe trait A {} p(2);
    #[cfg(off)] auto trait A {} p(3);
    #[cfg(off)] trait A<T = B<{ 3 }>> {} p(4);
    #[cfg(off)] trait A<T = u8>: B {} p(5);
    #[cfg(off)] const A: u8 = 1; p(6);
    #[cfg(off)] const A: V<{ 1 }> = V { a: { 1 } }; p(7);
    #[cfg(off)] const _: () = { fn f() {} }; p(8);
    #[cfg(off)] const A: usize = { 1 } + { 2 }; p(9);
    #[cfg(off)] static A: u8 = 1; p(0);
    #[cfg(off)] static mut A: V<A, B> = { 1 }; p(1);
    #[cfg(off)] type A = B; p(2);
    #[cfg(off)] type A<T> = V<T, { 1 }>; p(3);
    #[cfg(off)] type A = [u8; { 1 }]; p(4);
    #[cfg(off)] use a::b; p(5);
    #[cfg(off)] use a::{b, c::{d, e}}; p(6);
    #[cfg(off)] use a::*; p(7);
    #[cfg(off)] pub use a::b as c; p(8);
    #[cfg(off)] mod a {} p(9);
    #[cfg(off)] mod a { mod b { fn f() {} } } p(0);
    #[cfg(off)] pub mod a { } p(1);
    #[cfg(off)] extern "C" {} p(2);
    #[cfg(off)] unsafe extern "C" { fn f(); } p(3);
    #[cfg(off)] extern "C" { fn f(a: u8, ...); static X: u8; } p(4);
    #[cfg(off)] extern {} p(5);
    #[cfg(off)] extern crate a; p(6);
    #[cfg(off)] extern crate a as b; p(7);
    #[cfg(off)] macro_rules! m { () => {} } p(8);
    #[cfg(off)] macro_rules! m ( () => { 1 } ); p(9);
    #[cfg(off)] macro_rules! m [ () => {}; ]; p(0);
    #[cfg(off)] pub const fn f() -> u8 { 1 } p(1);
    #[cfg(off)] extern fn f() {} p(2);
    #[cfg(off)] m! { a, b } p(3);
    #[cfg(off)] m!(a, b); p(4);
    #[cfg(off)] m![]; p(5);
    #[cfg(off)] a::m! { a } p(6);
    #[cfg(off)] crate::m!(x); p(7);
}
mod items {
    use super::p;
    #[cfg(off)] fn f() {} pub fn i0() { p(8); }
    #[cfg(off)] fn f<A, B>(a: A, b: B) -> V<A, B> where A: T<B>, { a } pub fn i1() { p(9); }
    #[cfg(off)] fn f() where V<{ 1 }>: T { } pub fn i2() { p(0); }
    #[cfg(off)] fn f(a: V<{ 1 }>) -> V<{ N > 1 }> { a } pub fn i3() { p(1); }
    #[cfg(off)] fn f<const N: usize>() -> [u8; { N }] { [0; N] } pub fn i4() { p(2); }
    #[cfg(off)] const fn f() {} pub fn i5() { p(3); }
    #[cfg(off)] unsafe fn f() {} pub fn i6() { p(4); }
    #[cfg(off)] extern "C" fn f() {} pub fn i7() { p(5); }
    #[cfg(off)] unsafe extern "C" fn f() {} pub fn i8() { p(6); }
    #[cfg(off)] const unsafe extern "C" fn f() {} pub fn i9() { p(7); }
    #[cfg(off)] async fn f() {} pub fn i10() { p(8); }
    #[cfg(off)] pub fn f() {} pub fn i11() { p(9); }
    #[cfg(off)] pub(crate) fn f() {} pub fn i12() { p(0); }
    #[cfg(off)] pub(in crate::a) fn f() {} pub fn i13() { p(1); }
    #[cfg(off)] struct S; pub fn i14() { p(2); }
    #[cfg(off)] struct S {} pub fn i15() { p(3); }
    #[cfg(off)] struct S { a: V<A, B>, b: fn(A, B) -> C } pub fn i16() { p(4); }
    #[cfg(off)] struct S(A, V<A, B>); pub fn i17() { p(5); }
    #[cfg(off)] struct S<T>(T) where T: X<{ 1 }>; pub fn i18() { p(6); }
    #[cfg(off)] struct S<const N: usize = { 1 }>; pub fn i19() { p(7); }
    #[cfg(off)] struct S<T = V<{ 1 }>>(T); pub fn i20() { p(8); }
    #[cfg(off)] struct S<T>(T) where T: X, T: Y<{ 2 }>; pub fn i21() { p(9); }
    #[cfg(off)] struct S<T> where T: X, { a: T } pub fn i22() { p(0); }
    #[cfg(off)] enum E {} pub fn i23() { p(1); }
    #[cfg(off)] enum E { A, B(u8, V<A, B>), C { a: u8 }, D = 5 } pub fn i24() { p(2); }
    #[cfg(off)] enum E<T> where T: X, { A(T) } pub fn i25() { p(3); }
    #[cfg(off)] union U { a: u8, b: i8 } pub fn i26() { p(4); }
    #[cfg(off)] pub union U { a: u8 } pub fn i27() { p(5); }
    #[cfg(off)] impl A {} pub fn i28() { p(6); }
    #[cfg(off)] impl<T> A<T> { fn f() {} } pub fn i29() { p(7); }
    #[cfg(off)] impl A<{ 1 }> { fn f() {} } pub fn i30() { p(8); }
    #[cfg(off)] impl A<{ 1 }> for B<{ 2 }> {} pub fn i31() { p(9); }
    #[cfg(off)] impl<T, const N: usize> A<T, { N }> for [T; { N }] where T: X<{ 3 }>, { } pub fn i32() { p(0); }
    #[cfg(off)] unsafe impl A for B {} pub fn i33() { p(1); }
    #[cfg(off)] impl !A for B {} pub fn i34() { p(2); }
    #[cfg(off)] impl A for [u8; { 3 }] {} pub fn i35() { p(3); }
    #[cfg(off)] impl A for fn(B, C) -> D {} pub fn i36() { p(4); }
    #[cfg(off)] impl<T: Fn(A) -> B> C for T {} pub fn i37() { p(5); }
    #[cfg(off)] trait A {} pub fn i38() { p(6); }
    #[cfg(off)] pub trait A: B + C<{ 1 }> where D: E, { fn f(); const X: u8 = 1; type T; } pub fn i39() { p(7); }
    #[cfg(off)] unsafe trait A {} pub fn i40() { p(8); }
    #[cfg(off)] auto trait A {} pub fn i41() { p(9); }
    #[cfg(off)] trait A<T = B<{ 3 }>> {} pub fn i42() { p(0); }
    #[cfg(off)] trait A<T = u8>: B {} pub fn i43() { p(1); }
    #[cfg(off)] const A: u8 = 1; pub fn i44() { p(2); }
    #[cfg(off)] const A: V<{ 1 }> = V { a: { 1 } }; pub fn i45() { p(3); }
    #[cfg(off)] const _: () = { fn f() {} }; pub fn i46() { p(4); }
    #[cfg(off)] const A: usize = { 1 } + { 2 }; pub fn i47() { p(5); }
    #[cfg(off)] static A: u8 = 1; pub fn i48() { p(6); }
    #[cfg(off)] static mut A: V<A, B> = { 1 }; pub fn i49() { p(7); }
    #[cfg(off)] type A = B; pub fn i50() { p(8); }
    #[cfg(off)] type A<T> = V<T, { 1 }>; pub fn i51() { p(9); }
    #[cfg(off)] type A = [u8; { 1 }]; pub fn i52() { p(0); }
    #[cfg(off)] use a::b; pub fn i53() { p(1); }
    #[cfg(off)] use a::{b, c::{d, e}}; pub fn i54() { p(2); }
    #[cfg(off)] use a::*; pub fn i55() { p(3); }
    #[cfg(off)] pub use a::b as c; pub fn i56() { p(4); }
    #[cfg(off)] mod a {} pub fn i57() { p(5); }
    #[cfg(off)] mod a { mod b { fn f() {} } } pub fn i58() { p(6); }
    #[cfg(off)] pub mod a { } pub fn i59() { p(7); }
    #[cfg(off)] extern "C" {} pub fn i60() { p(8); }
    #[cfg(off)] unsafe extern "C" { fn f(); } pub fn i61() { p(9); }
    #[cfg(off)] extern "C" { fn f(a: u8, ...); static X: u8; } pub fn i62() { p(0); }
    #[cfg(off)] extern {} pub fn i63() { p(1); }
    #[cfg(off)] extern crate a; pub fn i64() { p(2); }
    #[cfg(off)] extern crate a as b; pub fn i65() { p(3); }
    #[cfg(off)] macro_rules! m { () => {} } pub fn i66() { p(4); }
    #[cfg(off)] macro_rules! m ( () => { 1 } ); pub fn i67() { p(5); }
    #[cfg(off)] macro_rules! m [ () => {}; ]; pub fn i68() { p(6); }
    #[cfg(off)] pub const fn f() -> u8 { 1 } pub fn i69() { p(7); }
    #[cfg(off)] extern fn f() {} pub fn i70() { p(8); }
    #[cfg(off)] m! { a, b } pub fn i71() { p(9); }
    #[cfg(off)] m!(a, b); pub fn i72() { p(0); }
    #[cfg(off)] m![]; pub fn i73() { p(1); }
    #[cfg(off)] a::m! { a } pub fn i74() { p(2); }
    #[cfg(off)] crate::m!(x); pub fn i75() { p(3); }
    pub fn all() { i0(); i1(); i2(); i3(); i4(); i5(); i6(); i7(); i8(); i9(); i10(); i11(); i12(); i13(); i14(); i15(); i16(); i17(); i18(); i19(); i20(); i21(); i22(); i23(); i24(); i25(); i26(); i27(); i28(); i29(); i30(); i31(); i32(); i33(); i34(); i35(); i36(); i37(); i38(); i39(); i40(); i41(); i42(); i43(); i44(); i45(); i46(); i47(); i48(); i49(); i50(); i51(); i52(); i53(); i54(); i55(); i56(); i57(); i58(); i59(); i60(); i61(); i62(); i63(); i64(); i65(); i66(); i67(); i68(); i69(); i70(); i71(); i72(); i73(); i74(); i75(); }
}
fn arms(x: i32) -> i32 {
    match x {
        #[cfg(off)] 1 => a, 0 => 4,
        #[cfg(off)]  2 => a, 1 => 5,
        #[cfg(off)] 1 => { a } 2 => 6,
        #[cfg(off)] 1 => { a }, 3 => 7,
        #[cfg(off)] 1 if a => b, 4 => 8,
        #[cfg(off)] 1 if a < b => c, 5 => 9,
        #[cfg(off)] 1 if let Some(x) = a => c, 6 => 0,
        #[cfg(off)]  c => d, 7 => 1,
        #[cfg(off)] A { a, .. } => b, 8 => 2,
        #[cfg(off)] A(a, b) => { c } 9 => 3,
        #[cfg(off)] A::<B, C>(a) => d, 10 => 4,
        #[cfg(off)] <A as B<C, D>>::E => f, 11 => 5,
        #[cfg(off)] 1..=5 => a, 12 => 6,
        #[cfg(off)] ..=5 => a, 13 => 7,
        #[cfg(off)] -1 => a, 14 => 8,
        #[cfg(off)] _ => if a { b } else { c } 15 => 9,
        #[cfg(off)] _ => if a { b } else { c }, 16 => 0,
        #[cfg(off)] _ => if a { b }, 17 => 1,
        #[cfg(off)] _ => match a { b => c, } 18 => 2,
        #[cfg(off)] _ => match a { b => c }.d, 19 => 3,
        #[cfg(off)] _ => { a }.b, 20 => 4,
        #[cfg(off)] _ => loop { } 21 => 5,
        #[cfg(off)] _ => { } 22 => 6,
        #[cfg(off)] _ => unsafe { a } 23 => 7,
        #[cfg(off)] _ => unsafe { a }.b(), 24 => 8,
        #[cfg(off)] _ => 'a: loop { } 25 => 9,
        #[cfg(off)] _ => 'a: { a } 26 => 0,
        #[cfg(off)] _ => return, 27 => 1,
        #[cfg(off)] _ => return a, 28 => 2,
        #[cfg(off)] _ => break, 29 => 3,
        #[cfg(off)] _ => a = b, 30 => 4,
        #[cfg(off)] _ => a += b, 31 => 5,
        #[cfg(off)] _ => a::<B, C>(), 32 => 6,
        #[cfg(off)] _ => m!(a, b), 33 => 7,
        #[cfg(off)] _ => m! { a }, 34 => 8,
        #[cfg(off)] _ => a as V<A, B>, 35 => 9,
        #[cfg(off)] _ => S { a, b }, 36 => 0,
        #[cfg(off)] _ => (a, b), 37 => 1,
        #[cfg(off)] &a => b, 38 => 2,
        #[cfg(off)] &mut (a, b) => c, 39 => 3,
        #[cfg(off)] ref a => b, 40 => 4,
        #[cfg(off)] ref mut a => b, 41 => 5,
        #[cfg(off)] (1, _) => a, 42 => 6,
        #[cfg(off)] [a, .., b] => c, 43 => 7,
        #[cfg(off)] m!(a, b) => c, 44 => 8,
        #[cfg(off)] "a" => b, 45 => 9,
        #[cfg(off)] 'a' => b, 46 => 0,
        #[cfg(off)] a::B => c, 47 => 1,
        #[cfg(off)] true => a, 48 => 2,
        #[cfg(off)] | 1 | 2 => a, 49 => 3,
        #[cfg(off)] _ => x < y, 50 => 4,
        #[cfg(off)] _ => while a { b } 51 => 5,
        #[cfg(off)] _ => for a in b { c } 52 => 6,
        _ => 0,
    }
}
struct F {
    #[cfg(off)] a: u8, f0: i32,
    #[cfg(off)] pub a: u8, f1: i32,
    #[cfg(off)] pub(crate) a: V<A, B>, f2: i32,
    #[cfg(off)] a: fn(A, B) -> C, f3: i32,
    #[cfg(off)] a: [u8; { 1 }], f4: i32,
    #[cfg(off)] a: V<{ 1 }, B>, f5: i32,
    #[cfg(off)] a: V<V<A, B>, C>, f6: i32,
    #[cfg(off)] a: &'static dyn Fn(A, B) -> C, f7: i32,
    #[cfg(off)] a: <A as B<C, D>>::E, f8: i32,
    #[cfg(off)] a: V<V<V<A, B>>>, f9: i32,
    #[cfg(off)] a: (A, B), f10: i32,
    #[cfg(off)] a: *const V<A, B>, f11: i32,
    #[cfg(off)] a: V<'a, B>, f12: i32,
    #[cfg(off)] a: impl_, f13: i32,
    #[cfg(off)] a: dyn T<A, B = C>, f14: i32,
    #[cfg(off)] a: [V<A, B>; 3], f15: i32,
    #[cfg(off)] a: V<{ N > 1 }, 2>, f16: i32,
    #[cfg(off)] a: V<-1, 2>, f17: i32,
    #[cfg(off)] a: V<Fn(A) -> B, C>, f18: i32,
    #[cfg(off)] a: unsafe extern "C" fn(A, B), f19: i32,
    #[cfg(off)] a: m!(A, B), f20: i32,
    #[cfg(off)] a: V<m![A, B], C>, f21: i32,
}
struct T(#[cfg(off)] u8, i32, #[cfg(off)] fn(A, B) -> C, i32, #[cfg(off)] [u8; { 1 }], i32, #[cfg(off)] V<{ 1 }, B>, i32, #[cfg(off)] V<V<A, B>, C>, i32, #[cfg(off)] &'static dyn Fn(A, B) -> C, i32, #[cfg(off)] <A as B<C, D>>::E, i32, #[cfg(off)] V<V<V<A, B>>>, i32, #[cfg(off)] (A, B), i32, #[cfg(off)] *const V<A, B>, i32, #[cfg(off)] V<'a, B>, i32, #[cfg(off)] impl_, i32, #[cfg(off)] dyn T<A, B = C>, i32, #[cfg(off)] [V<A, B>; 3], i32, #[cfg(off)] V<{ N > 1 }, 2>, i32, #[cfg(off)] V<-1, 2>, i32, #[cfg(off)] V<Fn(A) -> B, C>, i32, #[cfg(off)] unsafe extern "C" fn(A, B), i32, #[cfg(off)] m!(A, B), i32, #[cfg(off)] V<m![A, B], C>, i32, #[cfg(off)] pub V<A, B>, i32, #[cfg(off)] pub(crate) V<A, B>, i32, #[cfg(off)] pub (A, B), i32);
enum E {
    #[cfg(off)] A, V0,
    #[cfg(off)] A(u8, V<A, B>), V1,
    #[cfg(off)] A { a: V<A, B> }, V2,
    #[cfg(off)] A = 1, V3,
    #[cfg(off)] A = { 1 }, V4,
    #[cfg(off)] A = f::<A, B>(), V5,
    #[cfg(off)] A = B::<A, B>::C, V6,
    #[cfg(off)] A = 1 as V, V7,
    #[cfg(off)] A(u8) = 5, V8,
    #[cfg(off)] A = (1, 2).0, V9,
    #[cfg(off)] A = -1, V10,
    #[cfg(off)] A = <A as B<C, D>>::E, V11,
    #[cfg(off)] A = |a, b| c, V12,
    #[cfg(off)] A = x as V<A, B>, V13,
    #[cfg(off)] A = match 1 { _ => 2 }, V14,
    #[cfg(off)] A = if a { b } else { c }, V15,
    #[cfg(off)] A = 1 < 2, V16,
    #[cfg(off)] A = f(1, 2) + 3 << 4, V17,
}
struct I;
impl I {
    #[cfg(off)] fn f() {} fn f0() { p(7); }
    #[cfg(off)] fn f(&self) -> V<{ 1 }> { a } fn f1() { p(8); }
    #[cfg(off)] const C: V<{ 1 }> = V { a }; fn f2() { p(9); }
    #[cfg(off)] const C: u8 = 1; fn f3() { p(0); }
    #[cfg(off)] type T = V<{ 1 }, B>; fn f4() { p(1); }
    #[cfg(off)] m! { a, b } fn f5() { p(2); }
    #[cfg(off)] m!(a); fn f6() { p(3); }
    #[cfg(off)] unsafe fn f<T: A<{ 1 }>>() where T: B<{ 2 }> { } fn f7() { p(4); }
    #[cfg(off)] pub fn f() {} fn f8() { p(5); }
    #[cfg(off)] const fn f() {} fn f9() { p(6); }
}
trait Tr {
    #[cfg(off)] fn f(); fn t0() { p(7); }
    #[cfg(off)] fn f() {} fn t1() { p(8); }
    #[cfg(off)] const C: u8; fn t2() { p(9); }
    #[cfg(off)] const C: V<{ 1 }> = { 1 }; fn t3() { p(0); }
    #[cfg(off)] type T; fn t4() { p(1); }
    #[cfg(off)] type T: A<{ 1 }> + B; fn t5() { p(2); }
    #[cfg(off)] type T: A where Self: B<{ 1 }>; fn t6() { p(3); }
    #[cfg(off)] m! { a } fn t7() { p(4); }
    #[cfg(off)] m!(a); fn t8() { p(5); }
    #[cfg(off)] type T<'a> where Self: 'a; fn t9() { p(6); }
    #[cfg(off)] unsafe fn f() -> [u8; { 1 }]; fn t10() { p(7); }
    #[cfg(off)] const fn f(); fn t11() { p(8); }
    #[cfg(off)] async fn f(); fn t12() { p(9); }
}
impl Tr for I {
    #[cfg(off)] fn f() {} fn t0() { p(0); }
    #[cfg(off)] fn f(&self) -> V<{ 1 }> { a } fn t1() { p(1); }
    #[cfg(off)] const C: V<{ 1 }> = V { a }; fn t2() { p(2); }
}
extern "C" {
    #[cfg(off)] fn f();
    #[cfg(off)] fn f(a: V<{ 1 }>) -> u8;
    #[cfg(off)] pub fn f(a: u8, ...);
    #[cfg(off)] static X: u8;
    #[cfg(off)] static mut X: V<{ 1 }>;
    #[cfg(off)] type T;
    #[cfg(off)] m! { a }
    #[cfg(off)] safe fn f();
    #[cfg(off)] unsafe fn f();
    fn abs(x: i32) -> i32;
}
fn main() {
    s0(); s40(); s80(); s120(); tails(); inner(); items::all();
    let mut i = 0; while i < 53 { p(arms(i)); i += 1; }
    let f = F { f0: 0, f1: 1, f2: 2, f3: 3, f4: 4, f5: 5, f6: 6, f7: 7, f8: 8, f9: 9, f10: 0, f11: 1, f12: 2, f13: 3, f14: 4, f15: 5, f16: 6, f17: 7, f18: 8, f19: 9, f20: 0, f21: 1 }; p(f.f0); p(f.f1); p(f.f2); p(f.f3); p(f.f4); p(f.f5); p(f.f6); p(f.f7); p(f.f8); p(f.f9); p(f.f10); p(f.f11); p(f.f12); p(f.f13); p(f.f14); p(f.f15); p(f.f16); p(f.f17); p(f.f18); p(f.f19); p(f.f20); p(f.f21);
    let t = T(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 1, 2); p(t.0); p(t.1); p(t.2); p(t.3); p(t.4); p(t.5); p(t.6); p(t.7); p(t.8); p(t.9); p(t.10); p(t.11); p(t.12); p(t.13); p(t.14); p(t.15); p(t.16); p(t.17); p(t.18); p(t.19); p(t.20); p(t.21); p(t.22);
    p(E::V0 as i32 % 10); p(E::V1 as i32 % 10); p(E::V2 as i32 % 10); p(E::V3 as i32 % 10); p(E::V4 as i32 % 10); p(E::V5 as i32 % 10); p(E::V6 as i32 % 10); p(E::V7 as i32 % 10); p(E::V8 as i32 % 10); p(E::V9 as i32 % 10); p(E::V10 as i32 % 10); p(E::V11 as i32 % 10); p(E::V12 as i32 % 10); p(E::V13 as i32 % 10); p(E::V14 as i32 % 10); p(E::V15 as i32 % 10); p(E::V16 as i32 % 10); p(E::V17 as i32 % 10);
    I::f0(); I::f1(); I::f2(); I::f3(); I::f4(); I::f5(); I::f6(); I::f7(); I::f8(); I::f9(); I::t0(); I::t1(); I::t2(); I::t3(); I::t4(); I::t5(); I::t6(); I::t7(); I::t8(); I::t9(); I::t10(); I::t11(); I::t12(); p(unsafe { abs(-3) });
}
