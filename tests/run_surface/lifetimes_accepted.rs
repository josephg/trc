// What the check of lifetimes must accept.
#![allow(warnings)]
mod m0 {
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> &'a u8 { x }
}
mod m1 {
fn f<'a, 'b: 'a>(x: &'a u8, y: &'b u8) -> &'a u8 { y }
}
mod m2 {
fn f<'a>(x: &'a mut &'a u8, y: &'a u8) { *x = y; }
}
mod m3 {
fn f<'a, 'b>(x: &'a &'b u8) -> &'a &'a u8 { x }
}
mod m4 {
fn f<'a, 'b>(x: &'a &'b u8) -> &'b u8 { *x }
}
mod m5 {
fn f<'a, 'b>(x: &'a mut &'b mut u8) -> &'a mut u8 { *x }
}
mod m6 {
fn id<T>(t: T) -> T { t }
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> &'a u8 { id(x) }
}
mod m7 {
struct P<'a>(&'a u8);
fn f<'a, 'b>(x: P<'a>, y: P<'b>) -> P<'a> { P(x.0) }
}
mod m8 {
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> (&'a u8, &'b u8) { (x, y) }
}
mod m9 {
struct S<'a>(&'a u8);
impl<'a> S<'a> {
fn g(&self) -> &'a u8 { self.0 } }
}
mod m10 {
struct S { v: Vec<u8> }
impl S {
fn g(&self) -> &Vec<u8> { &self.v }
fn h<'x>(&self, y: &'x S) -> &'x Vec<u8> { y.g() } }
}
mod m11 {
fn f<'a>(v: &mut Vec<&'a u8>, x: &'a u8) { v.push(x); }
}
mod m12 {
fn f<'a, 'b>(v: &'a Vec<&'b u8>) -> &'b u8 { v[0] }
}
mod m13 {
fn f(x: &u8) -> Box<dyn Fn() -> u8 + '_> { let y = *x; Box::new(move || y) }
}
mod m14 {
trait T {}
impl<'a> T for &'a u8 {}
fn f<'a>(x: &'a u8) -> Box<dyn T + 'a> { Box::new(x) }
}
mod m15 {
trait T {}
fn f<'a, 'b>(x: &'a (dyn T + 'b)) -> &'a (dyn T + 'a) { x }
}
mod m16 {
trait T {}
fn f<'a, 'b>(x: &'a mut (dyn T + 'b)) -> &'a mut (dyn T + 'a) { x }
}
mod m17 {
fn f<'a, 'b: 'a>(x: fn(&'a u8), y: &'b u8) -> fn(&'b u8) { x }
}
mod m18 {
struct S<'a, 'b: 'a>(&'a u8, &'b u8);
fn f<'a, 'b>(s: S<'a, 'b>, x: &'b u8) -> &'a u8 { x }
}
mod m19 {
struct S<'a, 'b>(&'a &'b u8);
fn f<'a, 'b>(s: S<'a, 'b>, x: &'b u8) -> &'a u8 { x }
}
mod m20 {
fn f<'a, 'b>(x: &'a str, y: &'b str) -> &'a str { if x.is_empty() { "a" } else { x.trim() } }
}
mod m21 {
fn f<'a, 'b>(x: (&'a u8, &'b u8)) -> &'a u8 { let (a, b) = x; a }
}
mod m22 {
struct N<'a> { next: Option<&'a N<'a>>, v: &'a u8 }
fn f<'a, 'b>(n: &'b N<'a>) -> &'a u8 { n.next.unwrap().v }
}
mod m23 {
struct N<'a> { next: Option<&'a N<'a>>, v: &'a u8 }
fn f<'a, 'b>(n: &'b N<'a>) -> &'b N<'b> { n }
}
mod m24 {
fn f<'a>(x: &'a mut Vec<String>) -> &'a mut String { for s in x.iter_mut() { return s; } loop {} }
}
mod m25 {
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> [&'a u8; 2] { [x; 2] }
}
mod m26 {
struct S<'a>(&'a u8);
impl<'a> S<'a> {
fn new(x: &'a u8) -> Self { Self(x) } }
fn f<'b>(x: &u8, y: &'b u8) -> S<'b> { S::new(y) }
}
mod m27 {
use std::collections::HashMap;
fn f<'a, 'b>(m: &'b HashMap<&'a str, u8>, k: &str) -> Option<&'b u8> { m.get(k) }
}
mod m28 {
fn f<'a, 'b>(x: Option<&'b u8>, y: &'a u8) -> Option<&'a u8> { let _z = x?; Some(y) }
}
mod m29 {
fn f<'a, 'b>(x: &'a mut [u8]) -> (&'a mut [u8], &'a mut [u8]) { x.split_at_mut(1) }
}
mod m30 {
fn f<'a, 'b>(x: &'a mut &'b mut [u8]) -> &'b mut [u8] { std::mem::take(x) }
}
mod m31 {
struct L<'a> { s: &'a str }
impl<'a> L<'a> {
fn w(&mut self) -> &'a str { let (a, b) = self.s.split_at(1); self.s = b; a } }
}
mod m32 {
fn f<'a>(x: &'a Vec<String>) ->
impl Iterator<Item = &'a str> + 'a { x.iter().map(|s| s.as_str()) }
}
mod m33 {
fn f<'a, T: Clone>(x: &'a T, y: &T) -> T { y.clone() }
}
mod m34 {
enum E<'a> { A(&'a str), B { s: &'a str } }
fn f<'a, 'b>(x: &'b E<'a>) -> &'a str { match x { E::A(s) => s, E::B { s } => s } }
}
mod m35 {
trait T<'a> {
fn g(&self) -> &'a u8; } struct Q<'x>(&'x u8);
impl<'x> T<'x> for Q<'x> {
fn g(&self) -> &'x u8 { self.0 } }
}
mod m36 {
trait T {
fn g<'a>(&self, x: &'a u8) -> &'a u8; }
fn f<'a, 'b, Q: T>(q: Q, x: &'a u8, y: &'b u8) -> &'a u8 { q.g(x) }
}
mod m37 {
fn f<'a, 'b>(x: &'a String, y: &'b String) -> &'a str { x }
}
mod m38 {
fn f<'a, 'b>(x: &'a u8, y: &'b u8) where 'b: 'a { let mut v: Vec<&'a u8> = vec![]; v.push(y); v.push(x); }
}
mod m39 {
use std::rc::Rc; trait T {}
impl T for &u8 {}
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> Rc<dyn T + 'a> { Rc::new(x) }
}
mod m40 {
use std::borrow::Cow;
fn f<'a, 'b>(x: &'a str, y: &'b str) -> Cow<'a, str> { if y == "" { Cow::Borrowed(x) } else { y.to_string().into() } }
}
mod m41 {
struct C<'a> { f: Box<dyn Fn(&u8) -> u8 + 'a> }
fn f<'a>(x: &'a u8) -> C<'a> { C { f: Box::new(move |y| *x + *y) } }
}
mod m42 {
struct I<'a, T>(&'a [T]);
impl<'a, T> Iterator for I<'a, T> { type Item = &'a T;
fn next(&mut self) -> Option<&'a T> { let (a, b) = self.0.split_first()?; self.0 = b; Some(a) } }
}
mod m43 {
struct I<'a, T>(&'a mut [T]);
impl<'a, T> Iterator for I<'a, T> { type Item = &'a mut T;
fn next(&mut self) -> Option<&'a mut T> { let s = std::mem::take(&mut self.0); let (a, b) = s.split_first_mut()?; self.0 = b; Some(a) } }
}
mod m44 {
struct R<'a, 'b>(&'a mut &'b u8);
impl<'a, 'b> R<'a, 'b> {
fn g<'c>(&'c mut self) -> R<'c, 'b> { R(&mut *self.0) } }
}
mod m45 {
trait Y<'a> { type O;
fn t(&'a self) -> &'a &'a u8; }
impl<'a> Y<'a> for &'static u8 { type O = &'a u8;
fn t(&'a self) -> &'a &'a u8 { self } }
}
mod m46 {
struct M { m: Vec<(&'static str, Box<dyn Fn()>)> }
impl M {
fn w<S: Fn() + 'static>(mut self, k: &'static str, f: S) -> Self { self.m.push((k, Box::new(f))); self } }
}
mod m47 {
use std::any::Any; trait S: Any {
fn q(&self) {} }
impl dyn S {
fn is(&self) -> bool { true } } struct D(Box<dyn S + Send>);
impl D {
fn s(&self) -> &(dyn S + Send) { &*self.0 }
fn is(&self) -> bool { <dyn S>::is(self.s()) } }
}
mod m48 {
use std::borrow::Cow; struct E<'a> { m: Cow<'a, [u8]>, k: &'a u8 } struct Q(u8);
impl Q {
fn seg<'a>(&mut self, e: E<'a>) -> &mut Self { self }
fn f(&mut self, m: Cow<'_, [u8]>, k: &u8) -> &mut Self { self.seg(E { m, k }) } }
}
mod m49 {
fn f<'a, 'b>(v: &'a Vec<&'b u8>) -> &'b u8 { for x in v { return x; } loop {} }
}
mod m50 {
fn f<'a, 'b>(v: Vec<&'b u8>, y: &'a u8) -> &'b u8 { for x in v { return x; } loop {} }
}
mod m51 {
fn f<'a, 'b>(v: &[&'b u8], y: &'a u8) -> &'b u8 { for (i, x) in v.iter().enumerate() { return x; } loop {} }
}
mod m52 {
use std::rc::Rc;
fn f<'a, 'b>(v: Rc<&'b u8>, y: &'a u8) -> &'b u8 { *v }
}
mod m53 {
fn f<'a, T>(x: &'a u8, y: T) -> Box<dyn Fn() + 'a> where T: Fn() + 'a { Box::new(y) }
}
mod m54 {
fn f<'a, 'b, T>(x: &'a u8, y: T) -> Box<dyn Fn() + 'a> where T: Fn() + 'b, 'b: 'a { Box::new(y) }
}
mod m55 {
fn f<'a, T>(y: &'a T) -> Box<dyn std::any::Any + 'a> where T: 'static { Box::new(1) }
}
mod m56 {
fn g(x: &'static str) {}
fn f() { g("a") }
}
mod m57 {
fn f<'a>(x: &'a str) { let y: &'static str = "b"; let z: &'a str = y; }
}
mod m58 {
struct S<'a> { v: Vec<&'a str> }
impl<'a> S<'a> {
fn l(&self) -> Option<&'a str> { self.v.last().copied() }
fn m(&self) -> Option<&&'a str> { self.v.last() } }
}
mod m59 {
fn f<'a, 'b>(v: &mut Vec<&'a u8>, y: &'a u8) { let mut c = || v.push(y); c(); }
}
mod m60 {
fn f<'a, 'b>(v: &mut Vec<&'a u8>, w: &Vec<&'a u8>) { w.iter().for_each(|x| v.push(*x)); }
}
mod m61 {
fn f<'a, 'b>(v: &mut Vec<&'a u8>) { let mut c = |x: &u8| { let y = *x; }; c(&1); }
}
mod m62 {
fn f<'a, 'b>(v: &'a u8, w: &'b u8) -> Box<dyn Fn() -> u8 + 'a> { Box::new(move || *v) }
}
mod m63 {
fn f<'a, 'b>(v: &'a u8, w: &'b u8) ->
impl Fn() -> u8 + 'a { move || *v }
}
mod m64 {
fn f<'a, 'b>(v: &'a u8, w: &'b u8) -> Option<&'a u8> { Some(1).map(|_| v) }
}
mod m65 {
fn f<'a, 'b>(v: &'a str, w: &'b str) -> Vec<&'a str> { v.split(',').map(|x| x.trim()).collect() }
}
mod m66 {
fn f() { let c = |x: &u8, y: &u8| -> u8 { *x }; }
}
mod m67 {
trait A: 'static {
fn r(&self) -> &'static [u8];
fn m() -> Self where Self: Sized; } struct I<B: A>(B);
fn g<'x, B: A>(b: &'x B) -> Box<dyn Fn() + 'x> where B: Fn() { Box::new(move || b()) }
fn h<B: A + Fn()>(b: B) -> Box<dyn Fn()> { Box::new(b) }
}
mod m68 {
trait U<'a>: 'a {}
fn n<'a, F: U<'a> + 'a>(f: F) {}
fn g<'a, F: U<'a> + Send>(f: F) { n(f) }
}
mod m69 {
trait U: 'static {
fn go(self) where Self: Sized { n(self) } }
fn n<F: 'static>(f: F) {}
}
mod m70 {
fn f<'a, 'b>(v: &'a u8, w: &'b u8) -> Box<dyn Fn() -> u8 + 'a> { Box::new(move || *v) }
}
mod m71 {
fn f<'a, 'b>(v: &'a u8, w: &'b u8) -> Box<dyn Fn() -> u8 + 'a> { let c = move || *v; Box::new(move || c()) }
}
mod m72 {
fn f<T: Clone>(v: T) -> Box<dyn Fn()> { Box::new(|| ()) }
}
mod m73 {
fn f<'a, T: Clone + 'a>(v: T) -> Box<dyn Fn() -> T + 'a> { Box::new(move || v.clone()) }
}
mod m74 {
fn f<T: std::fmt::Debug>(v: T) -> Box<dyn Fn()> { let n = 1; let s = format!("{:?}", v); Box::new(move || println!("{s}{n}")) }
}
mod m75 {
fn f(v: &str) { let v = v.to_string(); std::thread::spawn(move || println!("{}", v)); }
}
mod m76 {
fn f(v: &'static str) { std::thread::spawn(move || println!("{}", v)); }
}
mod m77 {
struct S { a: u8 }
impl S {
fn g(&self) { let a = self.a; std::thread::spawn(move || println!("{}", a)); } }
}
mod m78 {
fn f<'a>(v: &'a [u8]) -> u8 { std::thread::scope(|s| { let h = s.spawn(|| v[0]); h.join().unwrap() }) }
}
mod m79 {
fn f() { let mut v: Vec<u8> = vec![]; let mut c = |x: &u8| { v.push(*x); }; c(&1); }
}
mod m80 {
fn f() { let c = |x: &u8| -> u8 { *x }; c(&1); }
}
mod m81 {
fn f() { let c = |x: &str| x.len(); c("a"); }
}
mod m82 {
fn f() { let c = |x: &str| x.to_string(); c("a"); }
}
mod m83 {
fn f() { let c = |x: &str, y: &mut String| y.push_str(x); let mut s = String::new(); c("a", &mut s); }
}
mod m84 {
fn f<'a>(v: &'a [&'a str]) -> Vec<&'a str> { v.iter().filter(|x: &&&'a str| x.len() > 1).map(|x: &&str| *x).collect() }
}
mod m85 {
fn f<'a>(v: &'a [&'a str]) -> Vec<&'a str> { v.iter().map(|x| *x).collect() }
}
mod m86 {
fn f<'a>(v: &'a [&'a str], w: &'a [&'a str]) -> Vec<&'a str> { v.iter().chain(w).copied().filter(|x| w.contains(x)).collect() }
}
mod m87 {
fn f<'a>(v: &'a str, p: fn(&str) -> &str) -> &'a str { p(v) }
}
mod m88 {
fn f<'a>(v: &'a str, w: &str, p: fn(&str) -> &str) -> &'a str { p(w); p(v) }
}
mod m89 {
fn f<'a>(v: &'a str, w: &str, p: &dyn Fn(&str) -> &str) -> &'a str { p(w); p(v) }
}
mod m90 {
fn f<'a, 'b>(v: &'a str, w: &'b str, p: &dyn for<'x> Fn(&'x str, &str) -> &'x str) -> &'a str { p(w, v); p(v, w) }
}
mod m91 {
fn f<'a, 'b>(v: &'a str, w: &'b str, p: Box<dyn Fn(&'a str) -> &'a str>) -> &'a str { p(v) }
}
mod m92 {
struct C<'a> { f: Box<dyn Fn(&'a str) -> &'a str + 'a> }
impl<'a> C<'a> {
fn g(&self, x: &'a str) -> &'a str { (self.f)(x) } }
}
mod m93 {
fn f<'a, F: Fn(&'a str)>(x: &'a str, g: F) { g(x) }
}
mod m94 {
fn f<'a>(x: &'a str, n: &'a str) ->
impl Iterator<Item = &'a str> + 'a { x.split(',').filter(move |p| *p != n) }
}
mod m95 {
fn f<'a>(v: &'a mut Vec<&'a str>) ->
impl FnMut(&'a str) + 'a { move |x| v.push(x) }
}
mod m96 {
fn f(v: &mut Vec<String>) { let mut add = |s: &str| v.push(s.into()); add("x"); add("y"); }
}
mod m97 {
fn f<'a>(v: &mut Vec<&'a str>, a: &'a str) { let mut add = |s: &'a str| v.push(s); add(a); add("y"); }
}
mod m98 {
fn f<'a>(v: &mut Vec<&'a str>, a: &'a str) { let mut add = |s| v.push(s); add(a); add("y"); }
}
mod m99 {
struct S<'a> { v: Vec<&'a str> }
impl<'a> S<'a> {
fn g(&mut self, o: Option<&'a str>) { o.map(|x| self.v.push(x)); } }
}
mod m100 {
struct S<'a> { v: Vec<&'a str> }
impl<'a> S<'a> {
fn g(&self) -> Option<&'a str> { self.v.first().map(|x| *x) } }
}
mod m101 {
struct S { v: Vec<String> }
impl S {
fn g<'a>(&'a self, k: &'a str) -> Box<dyn Iterator<Item = &'a String> + 'a> { Box::new(self.v.iter().filter(move |x| *x == k)) } }
}
mod m102 {
trait X {} trait It { type Item: X;
fn i(self) -> Self::Item; }
fn f<'a, T: It>(v: T) -> Box<dyn X + 'a> where T: 'a { Box::new(v.i()) }
}
mod m103 {
trait X {} trait It { type Item: X + 'static;
fn i(self) -> Self::Item; }
fn f<T: It>(v: T) -> Box<dyn X> { Box::new(v.i()) }
}
mod m104 {
trait X {} trait It { type Item: X;
fn i(self) -> Self::Item; }
fn f<T: It>(v: T) -> Box<dyn X> where T::Item: 'static { Box::new(v.i()) }
}
mod m105 {
trait X {}
impl<T: X> X for &T {} trait It { type Item: X; }
fn f<'a, T: It>(v: &'a T::Item) -> Box<dyn X + 'a> { Box::new(v) }
}
mod m106 {
fn f<'a>(x: &'a mut Vec<String>) -> &'a mut [String] { x }
}
mod m107 {
fn f<'a, 'b: 'a>(x: &'a &'b str) -> &'b str { x }
}
mod m108 {
fn f<'a, 'b: 'a>(x: &'a mut &'b mut str) -> &'a mut str { x }
}
mod m109 {
fn f<'a>(x: &'a Box<String>, y: &str) -> &'a str { x }
}
mod m110 {
fn f<'a>(x: &'a Box<String>, y: &str) -> &'a str { let z: &str = x; z }
}
mod m111 {
fn f() { let x = 0; let c = || &x; c(); }
}
mod m112 {
fn f<'a>(x: &'a u8) { let c = move || x; c(); let d = move || &*x; d(); }
}
mod m113 {
fn f<'a>(x: &'a mut Vec<u8>) { let mut c = || { x.push(1); x.len() }; c(); }
}
mod m114 {
struct A { x: u8, y: u8 }
fn f(mut a: A) { let mut c = || { a.x += 1; &a.y }; c(); }
}
mod m115 {
fn f(v: Vec<String>) ->
impl Fn(usize) -> String { move |i| v[i].clone() }
}
mod m116 {
fn f(v: Vec<String>) ->
impl Fn(usize) -> usize { move |i| { let s = &v[i]; s.len() } }
}
mod m117 {
fn f(mut v: Vec<String>) ->
impl FnMut(String) { move |i| { let s = &mut v; s.push(i) } }
}
mod m118 {
fn f(v: Vec<String>) -> Vec<usize> { (0..3).map(|i| &v[i]).map(|s| s.len()).collect() }
}
mod m119 {
fn f(o: Option<String>, d: String) -> String { let r = o.as_ref().unwrap_or_else(|| &d); r.clone() }
}
mod m120 {
fn f(o: Option<String>, d: String) -> String { let r = o.as_ref().map_or_else(move || d.len(), |s| s.len()); r.to_string() }
}
mod m121 {
static S: &str = "a";
fn f<'a>(x: &'a str) -> &'a str { S }
fn g() -> &'static str { S }
}
mod m122 {
static mut S: &str = "a";
fn f(x: &'static str) { unsafe { S = x; } }
}
mod m123 {
trait X {}
impl X for u8 {}
fn f<'a, T: X + 'a>(x: T) -> Box<dyn X + 'a> { Box::new(x) as Box<dyn X + 'a> }
}
mod m124 {
trait X {}
fn f<'a>(x: &'a dyn X) -> &'a (dyn X + 'a) { x as &(dyn X) }
}
mod m125 {
fn f<'a>(x: *const &'a u8) -> *const &'a u8 { x as *const _ as *const &'a u8 }
}
mod m126 {
fn f<'a>(x: *const &'a u8) -> *const &'static u8 { x as *const &'static u8 }
}
mod m127 {
fn f<'a>(x: *const &'a u8) -> *const &'static u8 { x as *const () as *const &'static u8 }
}
mod m128 {
use std::any::Any;
fn g(x: &u8) -> &dyn Any { x }
fn k<'a>(x: &'a u8) -> &'a (dyn Any + 'static) { g(x) }
}
mod m129 {
trait A: 'static {}
fn h(x: &dyn A) -> &(dyn A + 'static) { x }
}
mod m130 {
use std::marker::PhantomData; trait N {
fn g(&self) where Self: 'static; }
fn s<T: 'static + ?Sized>() {}
impl<T: ?Sized> N for PhantomData<T> {
fn g(&self) where Self: 'static { s::<T>() } }
}
mod m131 {
trait B: 'static {} trait R { type Item;
fn g(&self) where Self::Item: B { s::<Self::Item>() } }
fn s<T: 'static>() {}
}
mod m132 {
struct D<'a> { x: &'a str }
fn f<'a>(d: &mut D<'a>) { let c = |me: &mut D<'_>| { me.x.len() }; c(d); }
}
mod m133 {
fn f(v: &mut f32) { let c = |v: &mut f32| { let d = |_: u8| *v = 1.0; }; c(v); }
}
mod m134 {
use std::pin::Pin; trait T {} struct S<'a> { b: Pin<Box<dyn T + Send + 'a>> }
impl<'a> S<'a> {
fn g(&mut self) -> Pin<&mut (dyn T + Send)> { self.b.as_mut() } }
}
mod m135 {
fn f(v: &[u8]) { let mut o: Vec<&u8> = vec![]; v.iter().for_each(|x| o.push(x)); }
}
mod m136 {
fn g<F: FnMut(&u8)>(f: F) {}
fn f() { let mut o: Option<u8> = None; g(|x| o = Some(*x)); }
}
mod m137 {
fn g<'a, F: FnMut(&'a u8)>(x: &'a u8, f: F) {}
fn f(y: &u8) { let mut o: Option<&u8> = None; g(y, |x| o = Some(x)); }
}
mod m138 {
fn g<F>(f: F) where F: Fn(&u8) -> &u8 {}
fn f(y: &u8) { g(|x| x); }
}
mod m139 {
fn g<F>(f: F) where F: Fn(&u8, &u8) {}
fn f(y: &u8) { g(|x, y| { let z = if *x > 1 { x } else { y }; }); }
}
mod m140 {
fn g<F>(f: F) where F: for<'a> Fn(&'a u8, &u8) -> &'a u8 {}
fn f(y: &u8) { g(|x, y| x); }
}
mod m141 {
fn g<F: Fn(&str) -> &str>(f: F, x: &str) -> &str { f(x) }
}
mod m142 {
fn g<'a, 'b, F: Fn(&'a str) -> &'b str>(f: F, x: &'a str) -> &'b str { f(x) }
}
mod m143 {
fn g<'a, F: Fn(&'a str)>(f: F) { let s = "a"; f(s) }
}
mod m144 {
fn f<'a>(v: &mut Vec<&'a u8>, w: &'a [u8]) { w.iter().for_each(|x| v.push(x)); }
}
mod m145 {
fn f<'a>(w: &'a [u8]) -> Vec<&'a u8> { w.iter().filter(|x| **x > 2).collect() }
}
mod m146 {
fn f<'a>(w: &'a [u8]) -> Option<&'a u8> { w.iter().max_by(|a, b| a.cmp(b)) }
}
mod m147 {
fn f<'a>(w: &'a [&'a str], x: &'a str) -> Vec<&'a str> { w.iter().map(|y| if y.len() > 1 { *y } else { x }).collect() }
}
mod m148 {
fn f(mut w: Vec<String>) { w.sort_by(|a, b| a.cmp(b)); w.sort_by_key(|a| a.len()); w.dedup_by(|a, b| a == b); w.retain(|x| x.len() > 1); }
}
mod m149 {
fn f<'a>(w: &'a str) ->
impl Iterator<Item = &'a str> + 'a { w.split(' ').map(|x| x.trim()).filter(|x| !x.is_empty()) }
}
mod m150 {
fn f(m: &std::collections::HashMap<String, Vec<u8>>) -> usize { m.iter().map(|(k, v)| k.len() + v.len()).fold(0, |a, b| a + b) }
}
mod m151 {
fn f<T: Ord>(l: &[T]) -> Option<&T> { l.iter().fold(None, |a, b| match a { Some(a) if a > b => Some(a), _ => Some(b) }) }
}
mod m152 {
fn f<'a, I: Iterator<Item = &'a u8>>(i: I) -> Vec<&'a u8> { let mut v = vec![]; for x in i { v.push(x); } v }
}
mod m153 {
fn h<'a, I: Iterator<Item = &'a u8>>(i: I) -> &'a u8 { todo!() }
fn f<'a>(v: &'a [u8], w: &[u8]) -> &'a u8 { h(v.iter()) }
}
mod m154 {
fn h<F: FnOnce(&mut Vec<u8>) -> R, R>(f: F) -> R { f(&mut vec![]) }
fn f() { h(|v| v.push(1)); let n = h(|v| v.len()); }
}
mod m155 {
fn f(x: &std::cell::RefCell<Vec<u8>>) { let c = || x.borrow_mut(); c().push(1); }
}
mod m156 {
struct S<'a>(Vec<&'a u8>);
impl<'a> S<'a> {
fn e(&mut self, f:
impl Fn(&'a u8)) { for x in &self.0 { f(x) } }
fn g(&self) { let mut v = vec![]; for x in &self.0 { v.push(*x); } } }
}
mod m157 {
fn h(f: Box<dyn FnMut(&u8)>) {}
fn f() { h(Box::new(|x| { let y = x; })); }
}
mod m158 {
fn h<'a>(f: Box<dyn FnMut(&'a u8) + 'a>) {}
fn f() { h(Box::new(|x| { let y = x; })); }
}
mod m159 {
struct S { v: Vec<u8> }
impl S {
fn m(&mut self, i: Option<usize>) -> Option<&mut u8> { i.map(move |i| self.v.get_mut(i).unwrap()) } }
}
mod m160 {
struct S { v: Vec<u8> }
impl S {
fn m(&mut self, i: Option<usize>) -> Option<&mut u8> { i.map(|i| self.v.get_mut(i).unwrap()) } }
}
mod m161 {
fn o<'a, F: FnOnce() -> &'a mut u8>(f: F) -> &'a mut u8 { f() }
fn f(x: &mut u8) -> &mut u8 { o(|| &mut *x) }
}
mod m162 {
fn o<T, F>(f: F) -> T where F: FnOnce() -> T + Send { f() }
fn f(x: &mut u8) -> &mut u8 { o(move || &mut *x) }
}
mod m163 {
trait L {}
fn o<F>(f: F) where F: FnOnce() -> &'static dyn L {}
fn f<'a>(x: &'a u8, l: &'static dyn L) { o(|| { let _ = x; l }) }
}
mod m164 {
trait T {}
fn g<'a>(x: &'a mut (dyn T + 'static)) -> &'a mut (dyn T + 'a) { x }
}
mod m165 {
trait T {}
impl T for u8 {}
fn g<'a>(x: &'a mut u8) -> &'a mut (dyn T + 'a) { x }
}
mod m166 {
use std::marker::PhantomData; pub struct Dm<K, S = u8>(Vec<K>, S); pub struct It<'a, K, S = u8, M = Dm<K, S>> { map: &'a M, m: PhantomData<(S, K)> }
impl<K: Clone, S: Clone> Clone for It<'_, K, S> {
fn clone(&self) -> Self { mk(self.map) } }
fn mk<'a, K: 'a, S: 'a>(m: &'a Dm<K, S>) -> It<'a, K, S> { It { map: m, m: PhantomData } }
}
mod m167 {
pub struct A<'a, T = &'a u8>(&'a u8, T);
fn f<'a>(x: A<'a>) -> &'a u8 { x.1 }
}
mod m168 {
pub struct A<'a, T = &'static u8>(&'a u8, T);
fn f<'a>(x: A<'a>) -> &'static u8 { x.1 }
}
mod m169 {
pub struct A<T, U = Vec<T>>(T, U);
fn f<'a, 'b>(x: A<&'a u8>, y: &'b u8) -> &'a u8 { x.1[0] }
}
mod m170 {
pub struct A<T, const N: usize = 2>([T; N]);
fn f<'a>(x: A<&'a u8>, y: &u8) -> &'a u8 { x.0[0] }
}
mod m171 {
fn f<T, F>(mut a: F) where F: FnMut(&mut Vec<&'static u8>) -> T {}
fn g() { let p = |v: &mut Vec<&u8>| v.len(); f(p); }
}
mod m172 {
fn f<'a, T, F>(z: &'a u8, mut a: F) where F: FnMut(&'a u8) -> &'static u8 {}
fn g(z: &u8) { let p = |v: &u8| -> &'static u8 { &3 }; f::<u8, _>(z, p); }
}
mod m173 {
pub trait R { type O; } pub struct F<T: R, O = <T as R>::O>(T, Option<O>); pub struct W<O, S = u8>(Option<O>, S);
impl<T: R> F<T> {
fn g<'a>(&'a self, w: &'a W<T::O>) -> Option<&'a W<T::O>> { Some(w) }
fn h<'c>(&self, w: &'c W<T::O>) -> bool { let s = self.me(); s.g(w).is_some() }
fn me(&self) -> &Self { self } }
}
mod m174 {
trait Tr {}
fn f<'a>(a: *mut *mut (dyn Tr + 'a)) -> *mut *mut (dyn Tr + 'static) { a as _ }
}
mod m175 {
trait Tr {}
fn f<'a: 'b, 'b>(a: *mut (dyn Tr + 'a)) -> *mut (dyn Tr + 'b) { a as _ }
}
mod m176 {
trait Tr<'a> {}
fn f<'a>(a: *mut (dyn Tr<'a> + Send)) -> *mut dyn Tr<'a> { a as _ }
}
mod m177 {
fn f<'a, 'b>(a: *const &'a u8) -> *const &'b u8 { a as *const &'b u8 }
}
mod m178 {
struct C<'a>(fn(&'a u8));
fn f<'a>(c: C<'a>) { let _: C<'static> = c; }
}
mod m179 {
fn f<'a>(c: &'static u8, d: &'a u8) { let _: &'a u8 = c; let (_x, _): (&'a u8, &'a u8) = (c, d); }
}
mod m180 {
trait S<'a, 'b> {} trait U<'a, 'b>: S<'a, 'b> {}
fn f(x: &dyn for<'a, 'b> U<'a, 'b>) -> &dyn for<'a> S<'a, 'a> { x }
}
mod m181 {
fn s<T: 'static>() {}
fn f<A: Iterator<Item: 'static>>() { s::<A::Item>() }
}
mod m182 {
struct M<I>(I) where I: IntoIterator, I::Item: 'static;
fn f<'x>(_: M<Vec<&'x ()>>, s: &'x str) -> &'static str { s }
}
mod m183 {
pub struct R<'a> { a: &'a u32 }
fn f(x: Vec<R>, y: R) { let mut x = x; x.push(y); }
}
mod m184 {
fn f(mut x: &u8, y: &u8) { x = &3; }
}
mod m185 {
fn f<'a: 'b, 'b>(mut x: &'b u8, y: &'a u8) -> u8 { x = y; *x }
}
mod m186 {
fn f(x: &mut [u8], mut y: &[u8]) -> usize { while !y.is_empty() { x[0] = y[0]; y = &y[1..]; } y.len() }
}
mod m187 {
fn f(x: &mut &u8, y: &u8) { let ref mut z = *x; }
}
mod m188 {
fn f((mut x, y): (&u8, &u8)) { x = y; }
}
mod m189 {
pub struct F<'s> { b: &'s mut u8 }
impl<'s> F<'s> {
fn new(b: &'s mut u8) -> Self { F { b } } }
}
mod m190 {
use std::pin::Pin; pub struct S;
impl S {
fn a(self: Pin<&S>, f: &S) -> &S { self.get_ref() } }
}
mod m191 {
pub struct S { x: u32 }
impl S {
fn a(self: &S, f: &u32) -> &u32 { &self.x } }
}
mod m192 {
pub struct S { x: u32 }
impl S {
fn a(self: Box<&Self>, f: &u32) -> &u32 { &self.x } }
}
mod m193 {
pub struct S<'a> { d: &'a u32 }
impl<'a> S<'a> {
fn a(self: &Self, f: &u32) -> &u32 { self.d }
fn b(self: &S<'a>, f: &u32) -> &u32 { self.d } }
}
mod m194 {
fn id<'a>(x: &'a u32) -> &'a u32 { x }
fn same<T>(x: T) -> T { x }
fn f<'a>(x: &'a u32) -> &'a u32 { same::<&'a u32>(x) }
}
mod m195 {
fn one<'x: 'x>(x: &'x u32) {}
fn f<'a>(x: &'a u32) { one::<'a>(x); one::<'_>(x); }
}
mod m196 {
fn two<'x: 'x, 'y: 'y>(x: &'x u32, y: &'y u32) {}
fn f<'a, 'b>(x: &'a u32, y: &'b u32) { two::<'a, 'b>(x, y); }
}
mod m197 {
fn none<T>() {}
fn f<'a>(x: &'a u32) { none::<&'a u32>(); none::<Vec<(&'a u32, &'static str)>>(); }
}
mod m198 {
pub struct S<T>(T);
impl<T> S<T> {
fn m<U>(&self, u: U) -> U { u } }
fn f<'a, 'b>(s: S<&'a u32>, x: &'b u32) { s.m::<&'b u32>(x); }
}
mod m199 {
fn f<'a: 'b, 'b>(x: &'a u32, y: &'b u32) { let z: Option<&'b &'a u32> = None; }
}
mod m200 {
fn f<'a, 'b>(x: &'b &'a u32) { let z: Option<&'b &'a u32> = None; }
}
mod m201 {
pub struct S<'a, 'b: 'a>(&'a u8, &'b u8);
fn f<'a, 'b: 'a>(x: &'a u8, y: &'b u8) { let z: Option<S<'a, 'b>> = None; }
}
mod m202 {
fn f<'a, T: 'a>(x: &'a u32, t: T) { let z: Option<&'a T> = None; }
}
mod m203 {
pub trait T<'a> {
fn g(&'a self);
fn e(&'a self) { self.g() } }
}
mod m204 {
fn f<'a>(v: &'a [u32]) -> Vec<&'a u32> { v.iter().collect::<Vec<&'a u32>>() }
}
mod m205 {
fn f<'a>(v: &'a [&'a str]) -> Vec<&'a str> { v.iter().map(|x| *x).collect::<Vec<&'a str>>() }
}
mod m206 {
fn f<'a>(v: &'a str) -> std::borrow::Cow<'a, str> { std::convert::identity::<std::borrow::Cow<'a, str>>(v.into()) }
}
mod m207 {
type A<'a> = &'a isize; type B<'a> = Box<A<'a>>; pub struct C<'a> { f: Box<B<'a>> }
impl<'a> C<'a> {
fn n(b: Box<B<'a>>) -> Self { C { f: b } } }
}
mod m208 {
type A<'a> = &'a isize;
fn f(x: A) -> A { x }
}
mod m209 {
pub trait G<'a, T> {
fn get(&self) -> &'a T; }
fn f<'a: 'b, 'b, X: G<'a, u8>>(x: X, b: &'b u8) -> &'b u8 { x.get() }
}
mod m210 {
pub trait G<T> {
fn get(&self) -> T; }
fn need<X: G<T>, T>() {}
fn f<'a: 'b, 'b, X: G<&'a u8>>() { need::<X, &'a u8>() }
}
mod m211 {
pub trait G<T> {
fn get(&self) -> T; }
fn f<'a, X: G<&'a u8>>(x: X) -> &'a u8 { x.get() }
}
mod m212 {
pub trait G<'a> {
fn get(&self) -> &'a u8; }
fn f<'b, X: for<'a> G<'a>>(x: X) -> &'b u8 { x.get() }
}
mod m213 {
pub trait G<'a> {
fn get(&'a self) -> &'a u8; }
fn f<X: for<'a> G<'a>>(x: X) -> u8 { *x.get() }
}
mod m214 {
pub trait P<'a> { type O;
fn go(&'a mut self) -> Self::O; }
fn f<'a, X: P<'a>>(x: &'a mut X) -> X::O { x.go() }
}
mod m215 {
pub trait St<T> {} pub trait Re { type O; } pub struct Cx<T, S: St<T>>(T, S); pub struct Tb<'c, R: Re, S: St<R::O>>(&'c mut Cx<R::O, S>, Option<R>);
fn rows<'c, R: Re, S: St<R::O>>(c: &'c mut Cx<R::O, S>) -> Tb<'c, R, S> { Tb(c, None) } pub
fn f<'c, R: Re, S: St<R::O>>(r: &R, c: &'c mut Cx<R::O, S>) -> Option<&'c Cx<R::O, S>> { let t: Tb<R, S> = rows(c); Some(t.0) }
}
mod m216 {
pub trait C<B> where B: Iterator<Item: 'static> {
fn b() {
fn st<T: 'static>() {} st::<B::Item>(); } }
}
mod m217 {
use std::pin::Pin;
fn u1(mut a: Pin<&mut &[u8]>, n: usize) { *a = &a[n..]; }
}
mod m218 {
use std::cell::Cell; pub struct F<'a: 'b, 'b>(Cell<&'a u32>, Cell<&'b u32>);
fn f<'a, 'b>(x: Cell<&'a u32>, y: Cell<&'b u32>) -> F<'a, 'b> { F(x, y) }
}
mod m219 {
pub struct F<'a: 'b, 'b> { x: &'a u32, y: &'b u32 }
fn f<'a, 'b>(x: &'a u32, y: &'b u32) { let z = F { x, y }; }
}
mod m220 {
pub struct W<'a, T>(&'a T);
fn f<'a, 'b>(x: &'a &'b u8) -> W<'a, &'b u8> { W(x) }
}
mod m221 {
use std::cell::Cell; pub struct F<'a: 'b, 'b>(Cell<&'a u32>, Cell<&'b u32>);
fn f<'a: 'b, 'b>(x: Cell<&'a u32>, y: Cell<&'b u32>) -> F<'a, 'b> { F(x, y) }
}
mod m222 {
fn lt<'a: 'a>() -> &'a () { &() }
fn f<'a, 'b, 'u>(v: bool) where 'u: 'a, 'u: 'b { let _: &'u () = match v { true => lt::<'u>(), false => lt::<'u>() }; }
}
mod m223 {
pub trait T {
fn s(&self) -> &'static u8 where Self: 'static; }
impl<'a> T for &'a u8 {
fn s(&self) -> &'static u8 where Self: 'static { *self } }
}
mod m224 {
pub trait F<'a, 'b, T> {
fn e(u: &'b u32) -> &'a u32; } pub struct E<'a, 'b: 'a>(Option<&'a &'b ()>);
impl<'a, 'b> F<'a, 'b, E<'a, 'b>> for () {
fn e(u: &'b u32) -> &'a u32 { u } }
}
mod m225 {
pub trait F<T> {
fn e(t: T, u: &'static u32); }
impl<'a, 'b> F<&'a &'b u8> for () {
fn e(t: &'a &'b u8, u: &'static u32) { let x: &'a u8 = *t; } }
}
mod m226 {
pub trait T { type A<'a, 'b: 'a>; }
fn f<'a, 'b, X: T>(_: <X as T>::A<'a, 'b>, x: &'b str) -> &'a str { x }
}
mod m227 {
pub struct Sp<'p, P, V> { data: V, separator: &'p P, tail: usize } pub struct St<'ch, 'sep, P> { splitter: Sp<'sep, P, &'ch str>, skip: bool }
fn mk<'p, P, V>(v: V, p: &'p P) -> Sp<'p, P, V> { Sp { data: v, separator: p, tail: 0 } }
impl<'ch, 'sep, P: 'sep> St<'ch, 'sep, P> {
fn new(c: &'ch str, t: &'sep P) -> Self { St { splitter: mk(c, t), skip: false } } }
}
mod m228 {
pub trait B {}
impl<T> B for T {}
fn f<'a>(x: &'a u8) ->
impl B + 'a { x }
}
mod m229 {
pub trait B {}
impl<T> B for T {}
fn f(x: &u8) ->
impl B + '_ { x }
}
mod m230 {
pub trait B {}
impl<T> B for T {}
fn f<'a>(x: &'a u8) ->
impl B { 1u8 }
}
mod m231 {
fn f(x: &Vec<u8>) ->
impl Iterator<Item = &u8> { x.iter() }
}
mod m232 {
fn f(x: &Vec<u8>) ->
impl Iterator<Item = u8> + '_ { x.iter().map(|x| *x) }
}
mod m233 {
fn f<'a, 'b: 'a>(x: &'a u8, y: &'b u8) ->
impl Copy + 'a { y }
}
mod m234 {
fn f<'a, 'b>(x: &'a u8, y: &'b u8) ->
impl Copy + 'a { x }
}
mod m235 {
fn f<'a>(x: &'a u8) ->
impl Copy + use<'a> { x }
}
mod m236 {
fn f<'a>(x: &'a u8) ->
impl Fn() -> u8 + 'a { move || *x }
}
mod m237 {
fn f<'a>(x: &'a u8) ->
impl Fn() -> &'a u8 { move || x }
}
mod m238 {
fn f(x:
impl Fn(&u8) -> &u8, y: &u8) -> u8 { *x(y) }
}
mod m239 {
fn f<'a>(x:
impl Fn(&'a u8), y: &'a u8) { x(y) }
}
mod m240 {
fn f<'a>(x:
impl Iterator<Item = &'a u8>) -> Vec<&'a u8> { x.collect() }
}
mod m241 {
fn f(x:
impl Fn() + 'static) {}
fn g(y: &u8) { f(move || { let _ = *y; }) }
}
mod m242 {
fn f(x:
impl Fn()) {}
fn g(y: &u8) { f(move || { let _ = *y; }) }
}
mod m243 {
fn f(x:
impl Fn() + 'static) -> Box<dyn Fn()> { Box::new(x) }
}
mod m244 {
fn f<'a>(x:
impl Fn() + 'a) -> Box<dyn Fn() + 'a> { Box::new(x) }
}
mod m245 {
pub struct S { v: Vec<u8> }
impl S {
fn i(&self, o: &u8) ->
impl Iterator<Item = &u8> { self.v.iter() }
fn j<'a>(&'a self, o: &'a u8) ->
impl Iterator<Item = &'a u8> { self.v.iter().chain(Some(o)) } }
}
mod m246 {
pub trait T {
fn f(&self) ->
impl Copy; }
impl T for u8 {
fn f(&self) ->
impl Copy { self } }
}
mod m247 {
pub trait T {
fn g(&self) -> &u8;
fn f(&self) ->
impl Copy { self.g() } }
}
mod m248 {
fn f<'a, T: Copy>(x: &'a T) ->
impl Copy + 'a { x }
}
mod m249 {
fn f<T: Copy>(x: T) ->
impl Copy { x }
}
mod m250 {
fn f<'a>(x: &'a [u8], n: usize) ->
impl Iterator<Item = usize> + 'a { x.iter().enumerate().filter(move |x| x.0 > n).map(|x| x.0) }
}
mod m251 {
fn f<'a>(x: &'a u8, y:
impl Fn(&u8) -> bool + 'a) ->
impl Iterator<Item = &'a u8> + 'a { Some(x).into_iter().filter(move |x| y(x)) }
}
mod m252 {
use std::fmt::Debug;
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> (impl Debug + 'a,
impl Debug + 'b) { (x, y) }
}
mod m253 {
use std::fmt::Debug;
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> (impl Debug + 'a, &'b u8) { (x, y) }
}
mod m254 {
use std::fmt::Debug;
fn e(x: &dyn Debug) {}
fn f<'a>(x: &'a u8, y:
impl Debug) -> &'a u8 { e(&y); x }
}
mod m255 {
pub struct S(u32);
impl S { pub async
fn r(&self, f: &u32) -> &u32 { &self.0 } }
}
mod m256 {
pub async
fn g(x: &u32) -> &u32 { h().await; x } async
fn h() {}
}
mod m257 {
pub async
fn g<'a, 'b>(x: &'a u32, y: &'b u32) -> &'b u32 { if *x > 1 { return y; } &3 }
}
mod m258 {
pub async
fn g<'a>(v: &mut Vec<&'a u32>, y: &'a u32) { v.push(y); h().await; } async
fn h() {}
}
mod m259 {
pub async
fn g(x: &u32) -> Result<&u32, String> { let y = h(x).await?; Ok(y) } async
fn h(x: &u32) -> Result<&u32, String> { Ok(x) }
}
mod m260 {
pub async
fn g<F: Fn(&u8) -> &u8>(f: F, x: &u8) -> u8 { let y = |z: &u8| *f(z); h().await; y(x) } async
fn h() {}
}
mod m261 {
pub trait T { async
fn a(&self, x: &u8) -> &u8; }
impl T for u8 { async
fn a(&self, x: &u8) -> &u8 { self } }
}
mod m262 {
pub struct S; type Al = S;
impl S {
fn f(self: &Al, x: &u32) -> &u32 { x } }
}
mod m263 {
pub struct F<'a>(&'a ()); type Al = F<'static>;
impl Al {
fn f<'a>(self: &Al, x: &'a ()) -> &() { x } }
}
mod m264 {
pub trait R<'a> { type A; }
impl<'a, T: 'a> R<'a> for T { type A = &'a T; }
fn o<'a, T: 'a>() {}
fn t<'a, T>(_: <T as R<'a>>::A) { o::<'a, T>(); }
}
mod m265 {
pub trait R<'a> { type A; }
impl<'a, T: 'a> R<'a> for T { type A = &'a T; }
fn o<'a, T: 'a>() {} pub trait Q<'a, T> {
fn t(); }
impl<'a, T> Q<'a, T> for <T as R<'a>>::A {
fn t() { o::<'a, T>(); } }
}
mod m266 {
pub trait T1 { type A; } pub trait B { type A; } pub trait F<'a, T: 'a>: B<A = &'a T> {}
fn o<'a, T: 'a>() {}
fn i<'a, T: T1>(x: &dyn F<'a, T::A>) { o::<'a, T::A>(); }
}
mod m267 {
pub trait S1<'a> {}
impl<'a> S1<'a> for &'a u32 {} pub struct S2<'a>(&'a u32);
fn f(x: &u32) ->
impl S1 { x }
fn g(x: S2) ->
impl Into<S2> { x }
}
mod m268 {
pub struct S<T: 'static>(&'static T);
}
mod m269 {
pub struct S<T>(&'static T) where T: 'static;
}
mod m270 {
pub struct S<'a, T>(&'a T);
}
mod m271 {
pub struct S<'a, 'b>(&'a &'b u8);
}
mod m272 {
pub struct S<'a: 'static>(&'static &'a u8);
}
mod m273 {
pub struct N<T: 'static>(T); pub enum S<T: 'static> { A, B { x: u8, y: N<T> } }
}
mod m274 {
pub trait E: 'static {} pub struct S<T: E>(&'static T);
}
mod m275 {
pub trait E: 'static {} pub trait F: E {} pub struct N<T: 'static>(T); pub struct S<T: F>(N<T>);
}
mod m276 {
pub trait T1 { type O; } pub struct S<'a, T>(&'a T);
impl<'a, T> T1 for S<'a, T> { type O = &'a T; }
}
mod m277 {
pub trait T1<'a> { type O; }
impl<'a, T: 'a> T1<'a> for Vec<T> { type O = &'a T; }
}
mod m278 {
pub trait T1<'a> { type O; }
impl<'a, T> T1<'a> for &'a Vec<T> { type O = &'a T; }
}
mod m279 {
pub trait T1<'a> { type O; }
impl<'a, 'b: 'a> T1<'a> for &'b u8 { type O = &'a &'b u8; }
}
mod m280 {
pub trait T1<X> { type O; }
impl<'a, T> T1<&'a T> for u8 { type O = &'a T; }
}
mod m281 {
pub trait T1 { type O<'a> where Self: 'a; }
impl<T> T1 for Vec<T> { type O<'a> = &'a T where Self: 'a; }
}
mod m282 {
pub trait T1 { type O<'a> where Self: 'a; }
impl<T> T1 for Vec<T> { type O<'a> = &'a T where T: 'a; }
}
mod m283 {
pub trait T1 { type O<'a>; }
impl<T: 'static> T1 for Vec<T> { type O<'a> = &'a T; }
}
mod m284 {
pub trait T1 { type O<'a>; }
impl<T> T1 for Vec<T> { type O<'a> = Option<&'a u8>; }
}
mod m285 {
pub trait T1 { type O; }
impl<T> T1 for Vec<T> { type O = Box<dyn Fn(&T) -> &T>; }
}
mod m286 {
pub struct S<'a, I: Iterator>(&'a I::Item);
impl<'a, I: Iterator> Iterator for S<'a, I> { type Item = &'a I::Item;
fn next(&mut self) -> Option<Self::Item> { None } }
}
mod m287 {
pub struct S<K>(K);
impl<'a, K> IntoIterator for &'a S<K> { type Item = &'a K; type IntoIter = std::slice::Iter<'a, K>;
fn into_iter(self) -> Self::IntoIter { [].iter() } }
}
mod m288 {
use std::io::Write; pub struct W<'p>(&'p mut Vec<u8>);
impl<'p> Write for W<'p> {
fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { Ok(b.len()) }
fn flush(&mut self) -> std::io::Result<()> { Ok(()) } }
fn f<'p>(mut w: W<'p>, g:
impl FnOnce(&mut dyn Write)) -> W<'p> { g(&mut w); w }
}
mod m289 {
use std::cell::Cell;
fn f<'a, F: FnOnce(Cell<&'a u8>, u8) -> Cell<&'a u8>>(g: F, x: Cell<&'a u8>) -> Cell<&'a u8> { g(x, 1) }
}
mod m290 {
pub trait A { type I<'a>: 'a where Self: 'a; }
impl<'b> A for &'b () { type I<'a> = &'b () where Self: 'a; }
}
mod m291 {
pub trait A { type I: 'static + Sized; }
impl<T: 'static> A for Vec<T> { type I = T; }
}
mod m292 {
pub trait A<'a> { type I: 'a; }
impl<'x, 'y: 'x, T: 'x> A<'x> for (&'y u8, T) { type I = (&'y u8, T); }
}
mod m293 {
pub trait A<'a, 'b> { type I: 'b; }
impl<'x, 'y> A<'x, 'y> for u8 { type I = &'y u8; }
}
mod m294 {
pub trait A { type I: Clone + 'static; }
impl<T> A for Vec<T> { type I = fn(&u8) -> Box<dyn Fn(u8)>; }
}
mod m295 {
pub trait Foo<'t> {
fn foo(&'t self) -> &'t isize; }
fn any<F: for<'t> Foo<'t>>(f: &F) {}
fn some<F: for<'x> Foo<'x>>(f: &F) { any(f); }
}
mod m296 {
pub trait Foo<'t> {} pub trait Bar<'c>: for<'t> Foo<'t> {}
fn any<F: for<'t> Foo<'t>>(f: &F) {}
fn some<'x, F: Bar<'x>>(f: &F) { any(f); }
}
mod m297 {
pub trait Foo<'t> {}
impl<'a, T> Foo<'a> for T {}
fn any<F: for<'t> Foo<'t>>(f: &F) {}
fn some<F>(f: &F) { any(f); }
}
mod m298 {
pub trait Foo<'t> {}
fn any<F>(f: &F) where for<'t> F: Foo<'t> {}
fn some<F>(f: &F) where for<'t> F: Foo<'t> { any(f); }
}
mod m299 {
pub trait Foo<'t> {}
fn any<F>(f: F) where for<'t> &'t F: Foo<'t> {}
fn some<F>(f: F) where for<'t> &'t F: Foo<'t> { any(f); }
}
mod m300 {
pub struct F<'a>(&'a u32);
impl<'a> F<'a> { const C: &'a u32 = &22; }
fn f<'a>(_: &'a u32) -> &'a u32 { <F<'a>>::C }
}
mod m301 {
pub struct F<'a>(&'a u32);
impl<'a> F<'a> { const C: &'a u32 = &22; }
fn f<'a>(_: &'a u32) -> &'static u32 { F::C }
}
mod m302 {
pub trait F<'a> { const C: &'a u32; }
impl<'a, T> F<'a> for T { const C: &'a u32 = &22; }
fn f<'a>(_: &'a u32) -> &'static u32 { <()>::C }
}
mod m303 {
pub trait F<'a> { const C: &'a u32; }
fn f<'a, T: F<'a>>() -> &'a u32 { T::C }
}
mod m304 {
pub trait F<'a> { const C: &'a u32; }
impl<'a, T> F<'a> for T { const C: &'a u32 = &22; }
fn f() { let a = 22; match &a { <() as F<'static>>::C => {} &_ => {} } }
}
mod m305 {
pub struct A<'a>(&'a ());
impl A<'static> { const IC: i32 = 10; }
fn f<'a>(x: i32) { A::<'static>::IC; A::IC; }
}
mod m306 {
pub trait Y { const X: i32; } pub struct A<'a>(&'a ());
impl Y for A<'static> { const X: i32 = 10; }
fn f<'a>(x: i32) { match x { A::<'static>::X => (), _ => () } }
}
mod m307 {
pub trait Y { const X: i32; } pub struct A<'a>(&'a ());
impl<'a> Y for A<'a> { const X: i32 = 10; }
fn f<'a>(x: i32) -> i32 { A::<'a>::X + <A<'a> as Y>::X }
}
mod m308 {
pub struct E<'a, 'b: 'a>(Option<&'a &'b ()>);
impl<'a, 'b> E<'a, 'b> { const I: fn(&'b u32) -> &'a u32 = { |u| u }; }
fn f<'a, 'b: 'a>(b: &'b u32) -> &'a u32 { <E>::I(b) }
}
mod m309 {
pub struct P<'a> { s: &'a str }
impl<'a> P<'a> { const E: &'static str = "x"; const N: Option<&'a str> = None;
fn g(&self) -> &'static str { Self::E }
fn h(&self) -> Option<&'a str> { Self::N }
fn i(&mut self) -> &'a str { let r = &Self::N; self.s = "a"; r.unwrap_or(Self::E) } }
}
mod m310 {
pub struct P<'a> { s: &'a str }
impl<'a> P<'a> { const N: Option<&'a str> = None;
fn h(&self) -> &'static Option<&'a str> { &Self::N }
fn k(&self) -> &'static str { match Self::N { Some(x) => "a", None => "b" } } }
}
mod m311 {
pub trait V<'d> { const E: &'static [&'static str]; type T: 'd; const D: Option<Self::T>;
fn v(&self) -> Option<Self::T> { Self::D } } pub struct S<'a>(&'a u8);
impl<'d: 'a, 'a> V<'d> for S<'a> { const E: &'static [&'static str] = &["a"]; type T = &'d str; const D: Option<&'d str> = None; }
fn f<'d>(s: &S<'_>) -> Option<&'d str> { let _ = <S as V<'d>>::E.len(); <S<'_> as V<'d>>::D }
}
mod m312 {
fn f() { let v: Vec<Vec<i32>> = vec![vec![1]]; let mut w = vec![2]; let l: Vec<&i32> = v.iter().chain(std::iter::once(&w)).filter_map(|x| x.first()).collect(); drop(l); w.push(1); }
}
mod m313 {
fn f() { let mut w = vec![1, 2]; let l: Vec<i32> = w.iter().scan(0, |a, x| { *a += 1; Some(*x) }).collect(); w.push(1); drop(l); }
}
mod m314 {
fn f<'a>(v: &'a [&'static str]) -> Vec<&'static str> { v.iter().filter_map(|x| x.strip_prefix("a")).collect() }
}
mod m315 {
fn u3(mut a: std::pin::Pin<&mut &[u8]>, n: usize) { *a = &a[n..]; }
}
mod m316 {
fn f() { let mut w = vec![1, 2]; let l: Vec<&i32> = w.iter().map(|x| x).collect(); drop(l); w.push(1); }
}
mod m317 {
fn f() { let mut w = vec![1, 2]; let l: Vec<&i32> = w.iter().map(|x: &i32| -> &i32 { x }).collect(); drop(l); w.push(1); }
}
mod m318 {
fn f() { let mut w = vec![1, 2]; let l: Vec<i32> = w.iter().map(|x| *x).collect(); w.push(1); drop(l); }
}
mod m319 {
fn f() { let mut w = vec![1, 2]; let l = w.iter().map(|x| x.clone()).max(); w.push(1); drop(l); }
}
mod m320 {
fn f() { let (mut u, mut w) = (1, 2); let g = |x| x; let a = g(&u); w = 3; drop(a); let b = g(&w); drop(b); }
}
mod m321 {
fn f() { let (mut u, mut w) = (1, 2); let a = { let g = |x| x; g(&u) }; let b = &w; w = 3; drop(a); }
}
mod m322 {
fn f() { let mut w = vec![1, 2]; for i in 0..3 { let l: Vec<&i32> = w.iter().map(|x| x).collect(); let n = l.len() as i32; w.push(n); } }
}
mod m323 {
fn f() { let mut w = vec![1, 2]; let mut k: Vec<&i32> = vec![]; for i in 0..3 { k = w.iter().map(|x| x).collect(); w.push(i); } }
}
mod m324 {
fn f() { let mut w = vec![1, 2]; let mut k: Vec<&i32> = vec![]; for i in 0..3 { w.push(i); k = w.iter().map(|x| x).collect(); println!("{:?}", k); } }
}
mod m325 {
pub trait D<'a> {} pub trait O: for<'a> D<'a> {}
impl<T> O for T where T: for<'a> D<'a> {}
impl<'d, 'a> D<'d> for &'a str {}
fn w<T: O>() {}
fn f() { w::<&'static str>(); }
}
mod m326 {
pub trait D<'a> {} pub trait O: for<'a> D<'a> {}
impl<T> O for T where T: for<'a> D<'a> {}
impl<'d> D<'d> for String {}
impl<'d, T: D<'d>> D<'d> for Vec<T> {}
fn w<T: O>(_: T) {}
fn f() { w(vec![String::new()]); w(vec![vec![String::new()]]); }
}
mod m327 {
pub trait F<'a> {} pub struct S<'a>(&'a mut u32);
impl<'a, 'b> F<'b> for S<'a> {}
fn t<'a, T>(d: &'a mut u32) where T: for<'b> F<'b> {}
fn f() { t::<S>(&mut 42); }
}
mod m328 {
pub trait F<X> {} pub struct S;
impl<'a> F<(&'a u8, &'a u8)> for S {}
fn w<T>() where T: for<'a> F<(&'a u8, &'a u8)> {}
fn f() { w::<S>(); }
}
mod m329 {
pub trait F<X> {} pub struct S;
impl<'a, 'b> F<(&'a u8, &'b u8)> for S {}
fn w<T>() where T: for<'a> F<(&'a u8, &'a u8)> {}
fn f() { w::<S>(); }
}
mod m330 {
pub trait F<X> {} pub struct S;
impl<'a> F<&'a u8> for S {}
fn w<T>() where T: for<'a> F<&'a u8> {}
fn f() { w::<S>(); }
}
mod m331 {
pub trait F<X> {}
impl<'a, 'b> F<&'a u8> for &'b u32 {}
fn w<T>() where T: for<'a> F<&'a u8> {}
fn f<'a>() { w::<&'a u32>(); }
}
mod m332 {
pub trait F<X> {} pub trait B<X> {}
impl<'a, X, T> F<X> for &'a mut T where T: F<X> + B<X> {}
impl<'a, X, T> B<X> for &'a mut T where T: B<X> {}
fn n<T>(mut t: T) where T: for<'a> F<&'a u8> + for<'b> B<&'b u8> { n(&mut t); }
}
mod m333 {
pub trait F<X> {} pub trait B<X> {}
impl<'a, X, T> F<X> for &'a mut T where T: F<X> + B<X> {}
impl<'a, X, T> B<X> for &'a mut T where T: B<X> {}
fn n<'b, T>(mut t: T) where T: B<&'b u8> { n(&mut t); }
}
mod m334 {
fn t(x:
impl FnOnce(&u32)) {}
fn f() { let g = |_: &u32| (); t(g); t(|_| ()); t(|x| drop(x)); }
}
mod m335 {
fn t(x:
impl FnOnce(&u32)) {}
fn f() { let g = |_: &_| (); t(g); }
}
mod m336 {
fn t(x:
impl FnOnce(&u32, &u32, u32)) {}
fn f() { let g = |x: &u32, y: &_, z| (); t(g); }
}
mod m337 {
fn t(x:
impl FnOnce(u32)) {}
fn f() { let g = |_| (); t(g); }
}
mod m338 {
fn t<'a>(y: &'a u32, x:
impl FnOnce(&'a u32)) {}
fn f() { let g = |_| (); t(&1, g); }
}
mod m339 {
fn t(x:
impl FnOnce((&u32, u8))) {}
fn f() { let g = |(a, b): (&u32, u8)| (); t(g); t(|(a, b)| ()); }
}
mod m340 {
pub trait Foo {}
impl<T: Fn(&())> Foo for T {}
fn baz<T: Foo>(_: T) {}
fn f() { baz(|_: &()| ()); }
}
mod m341 {
pub trait Foo {}
impl<T: Fn(u8)> Foo for T {}
fn baz<T: Foo>(_: T) {}
fn f() { baz(|_| ()); }
}
mod m342 {
fn f() { let g = |x| (); let h: fn(u8) = g; h(1); }
}
mod m343 {
fn f() { let g: fn(&u8) = |x| (); let b: Box<dyn Fn(&u8)> = Box::new(|x| ()); g(&1); b(&1); }
}
mod m344 {
fn f() { let mut v = vec![(1, "a")]; let k = |x: &(i32, &str)| x.0; v.sort_by_key(k); let c = |a: &_, b: &_| std::cmp::Ord::cmp(a, b); v.sort_by(c); }
}
mod m345 {
fn i(b: &mut [u8], f:
impl FnOnce(&mut [u8]) -> usize) -> usize { f(b) }
fn o(b: &mut [u8], g:
impl FnOnce(&mut [u8]) -> usize) -> usize { let c = |b: &mut [u8]| g(b); i(b, c) }
}
// Types that name an item of the block that a closure is in.
mod m346 {
mod g { pub type Ty = u32; }
fn f(i: &mut [u32]) {
    use g::Ty;
    let mut n = 0;
    let mut slot = |t: &mut Ty| { n += *t; };
    for i in i { slot(i); if *i == 1 { *i = 2; } slot(i); }
}
fn h(k: u32) {
    #[derive(Clone, Copy)] struct M { a: u32 }
    let mut ms = vec![M { a: 1 }];
    let root = |ms: &[M], l: u32| ms[l as usize].a;
    let a = root(&ms, k);
    ms[0].a = 2;
    if a == 1 { root(&ms, 1); }
}
fn inner() {
    struct M(u8);
    {
        struct M(u16);
        let mut m = M(1);
        let c = |m: &mut M| m.0 += 1u16;
        c(&mut m); m.0 = 3; c(&mut m);
    }
}
}
// A closure may count on what the types say that it is asked to give.
mod m347 {
struct Bounded<'a, 'b: 'static>(&'a u8, [&'b (); 0]);
fn f() { let n: Box<dyn FnOnce(&u8) -> Bounded<'static, '_>> = Box::new(|x| Bounded(x, [])); }
fn g<'x>(u: &'x u8) { let n: Box<dyn for<'a> Fn(&'a u8, &'a &'x u8) -> &'a u8> = Box::new(|a, b| a); }
}
// What a parameter outlives in a closure.
mod m348 {
struct Out<'h: 's, 's>(*mut (&'s (), &'h ()));
impl<'h, 's> Out<'h, 's> { fn need<T: 'h>(self) {} }
fn need<'a, T: 'a>(x: &'a T) -> &'a T { x }
fn take<'s, T>(t: T, f: impl for<'h> FnOnce(Out<'h, 's>, &'h T)) {}
fn a<T>(t: T) { take(t, |p, t| p.need::<T>()); }
fn b<T: 'static>(t: T) { take(1, |p, t| p.need::<T>()); }
fn c<T>(v: Vec<T>) { let k = |x: &T| { need(x); }; v.iter().for_each(k); v.iter().map(|x| need(x)).count(); v.iter().filter(|x| { need(*x); need(x); true }).count(); }
fn d<T: Clone>(v: Vec<T>, o: &T) { let k: Box<dyn Fn(&T) -> T + '_> = Box::new(|x| need(x).clone()); let j = |x: &T| need(o).clone(); j(&k(o)); }
}
mod m349 {
struct Out<'h, 's: 'h>(*mut (&'s (), &'h ()));
impl<'h, 's> Out<'h, 's> { fn need<T: 'h>(self) {} }
fn take<'s>(f: impl for<'h> FnOnce(Out<'h, 's>)) {}
fn a<T>() { take(|p| p.need::<T>()); }
fn b<W: Fn(u8) + Sync>(w: W) { std::thread::scope(|s| { let w = &w; let mut k = |t: u8| { std::thread::Builder::new().spawn_scoped(s, move || w(t)).unwrap(); }; k(1); k(2); }) }
}
// What crates have: rustls, zerovec, serde_bytes, tar, specs, hashbrown, skrifa, virtue, boa, cranelift, lsm-tree, process-wrap, jsonschema, xcursor.
mod m350 {
struct G<F: FnMut(&mut u32)>(F); impl<F: FnMut(&mut u32)> Drop for G<F> { fn drop(&mut self) {} } fn mk(a: &u32) -> G<impl FnMut(&mut u32)> { G(|t: &mut u32| *t = 0) }
fn f(a: &mut u32) { let g = mk(a); *a = 1; }
}
mod m351 {
struct G<'a, F: FnMut(&mut u32)>(F, &'a u8); fn mk(a: &u32) -> G<'static, impl FnMut(&mut u32)> { G(|t: &mut u32| *t = 0, &0) }
fn f(a: &mut u32) { let g = mk(a); *a = 1; drop(g); }
}
mod m352 {
struct G<F: FnMut(&mut u32)>(F); fn mk(a: &u32) -> Result<G<impl FnMut(&mut u32)>, String> { Ok(G(|t: &mut u32| *t = 0)) }
fn f(a: &mut u32) -> Result<(), String> { let g = mk(a)?; *a = 1; drop(g); Ok(()) }
}
mod m353 {
struct T(u32); impl T { fn mk(&self) -> impl FnMut(&mut u32) { |t: &mut u32| *t = 0 }
fn f(&mut self) { let g = self.mk(); self.0 = 1; drop(g); } }
}
mod m354 {
struct T(u32); impl T { fn mk(&self) -> impl FnMut(&mut T) { |t: &mut T| t.0 = 0 }
fn f(&mut self, h: &dyn Fn(&mut Self, usize) -> u64) { let mut g = self.mk(); h(self, 1); drop(g); } }
}
mod m355 {
struct N<'a>(&'a u32); impl<'a> From<&'a u32> for N<'a> { fn from(a: &'a u32) -> Self { N(a) } } trait V<'t>: Sized { fn b(&mut self, n: &'t u32) {} fn a<M: Into<N<'t>>>(&mut self, n: M) { let n = n.into(); self.b(n.0) } }
}
mod m356 {
struct N<'a>(&'a u32); trait V<'t>: Sized { fn b(&mut self, n: &'t u32) {} fn a<M: Into<N<'t>>>(&mut self, n: M) { let n: N<'t> = n.into(); self.b(n.0) } }
}
mod m357 {
struct N<'a, 'b> { s: &'a str, p: Option<&'b N<'b, 'a>> } fn push<'a, 'b, 'n>(me: &'n N<'a, 'b>, s: &'a str) -> N<'a, 'n> { N { s, p: Some(me) } }
}
mod m358 {
use std::any::Any; trait C: Any {} impl dyn C + '_ { fn d<T: 'static>(&self) -> Option<&T> { (self as &dyn Any).downcast_ref() } fn r(&self) -> bool { self.d::<u32>().is_some() } }
}
mod m359 {
trait De<'de> {} fn o<'de, T: De<'de>>(i: &'de str, k: u8) -> impl Iterator<Item = Option<T>> + 'de { let _ = (i, k); std::iter::empty::<u8>().map(|_| None) } fn it<'de, T: De<'de>>(i: &'de str) -> impl Iterator<Item = Option<T>> + 'de { o(i, 1) }
}
mod m360 {
fn c<'a, K: AsRef<[u8]> + 'a>(k: &'a K, n: u8) -> impl Iterator<Item = u8> + 'static { let _ = k; 0..n } fn r<K: AsRef<[u8]>>(k: K) -> Box<dyn Iterator<Item = u8>> { Box::new(c(&k, 3)) }
}
mod m361 {
mod m { pub trait W<'a>: 'a { type Output: 'a; } impl<'a, F: 'a, R: 'a> W<'a> for F where F: FnOnce(&u8) -> R { type Output = R; } } struct P(u64); impl P { fn g(&self) -> impl crate::m361::m::W<Output = u64> { move |s: &u8| self.0 / *s as u64 } }
}
mod m362 {
fn p(c: &str) -> String { let is = |&ch: &char| -> bool { ch == ';' }; c.chars().skip_while(is).take_while(|ch| !is(ch)).collect() }
}
mod m363 {
struct T<'a, C, U: Default, F: Fn(&mut C) -> &mut U> { c: &'a mut C, v: U, p: F } impl<'a, C, U: Default, F: Fn(&mut C) -> &mut U> T<'a, C, U, F> { fn new(c: &'a mut C, p: F) -> Self { let v = std::mem::take(p(c)); T { c, v, p } } fn get(&mut self) -> (&mut C, &mut U) { (&mut *self.c, &mut self.v) } } struct X<'a, 'b> { o: Vec<u8>, l: &'a mut Vec<&'b str> } impl<'a, 'b> X<'a, 'b> { fn f(&mut self) { let mut g = T::new(self, |x| &mut x.o); let (c, o) = g.get(); o.push(1); c.l.clear(); } }
}
mod m364 {
use std::fmt::Display; type B = Box<dyn Display + Send + Sync>; struct N(Vec<B>); impl N { fn v(&self) -> impl Iterator<Item = &B> + ExactSizeIterator { self.0.iter() } } fn fv<'a, I: ExactSizeIterator + Iterator<Item = &'a B>>(mut v: I) -> String { v.next().unwrap().to_string() } struct W { n: N } impl Display for W { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{}", fv(self.n.v())) } }
}
mod m365 {
struct U<const L: usize>([u64; L]); trait M { type P: 'static; fn p(&self) -> &Self::P; } struct F<const L: usize>(U<L>); impl<const L: usize> M for F<L> { type P = U<L>; fn p(&self) -> &U<L> { &self.0 } }
}
mod m366 {
fn p(c: &str) { let is = |&ch: &char| -> bool { ch == ';' }; let f = |ch: &char| !is(ch); }
}
mod m367 {
use std::fmt::Display; type B = Box<dyn Display>; struct N(Vec<B>); impl N { fn v(&self) -> impl Iterator<Item = &B> { self.0.iter() } fn w(&self) { fv(self.v()) } } fn fv<'a, I: Iterator<Item = &'a B>>(mut v: I) {}
}
mod m368 {
struct T<'a, C, F: Fn(&mut C) -> &mut u8> { c: &'a mut C, p: F } impl<'a, C, F: Fn(&mut C) -> &mut u8> T<'a, C, F> { fn new(c: &'a mut C, p: F) -> Self { todo!() } fn get(&mut self) { } } struct X<'a> { o: u8, l: &'a mut u8 } impl<'a> X<'a> { fn f(&mut self) { let mut g = T::new(self, |x| &mut x.o); g.get(); } }
}
mod m369 {
struct S(Vec<String>);
impl S { fn group(&mut self, f: impl FnOnce(&mut S) -> Result<(), String>) -> Result<&mut Self, String> { f(self)?; Ok(self) } fn punct(&mut self, c: char) -> &mut Self { self.0.push(c.into()); self } }
fn go(b: &mut S, k: u8) -> Result<(), String> { match k { 0 => b.group(|b| { b.punct('0'); Ok(()) })?, 1 => b.group(|b| { b.punct('1'); Ok(()) })?, _ => b, }; b.punct(','); Ok(()) }
fn run() { let mut s = S(vec![]); for k in 0..3 { go(&mut s, k).unwrap(); } println!("{:?}", s.0); }
}
mod m370 {
struct A<const N: usize>([u8; N]);
trait Visitor<'de>: Sized { type Value; fn visit<E>(self, v: &'de [u8]) -> Result<Self::Value, E> { let _ = v; loop {} } }
struct B<const N: usize>;
impl<'de, const N: usize> Visitor<'de> for B<N> { type Value = &'de A<N>;
  fn visit<E>(self, v: &'de [u8]) -> Result<Self::Value, E> { let b: &[u8; N] = v.try_into().ok().unwrap(); let b = unsafe { &*(b as *const [u8; N] as *const A<N>) }; Ok(b) } }
struct C<T, const N: usize>(std::marker::PhantomData<T>);
fn run() { println!("{}", B::<2>.visit::<()>(&[1, 2]).unwrap().0[1]); let _ = C::<u8, 1>(std::marker::PhantomData); }
}
mod m371 {
struct T { items: usize, l: Vec<u8> }
struct Guard<'a, F: FnMut(&mut T)>(T, F, std::marker::PhantomData<&'a ()>);
impl<'a, F: FnMut(&mut T)> Drop for Guard<'a, F> { fn drop(&mut self) { (self.1)(&mut self.0) } }
impl T { fn prepare(&self, n: usize) -> Result<Guard<'static, impl FnMut(&mut T)>, String> { Ok(Guard(T { items: 0, l: vec![0; n] }, |t: &mut T| t.items = 0, std::marker::PhantomData)) }
  fn resize(&mut self, n: usize, hasher: &dyn Fn(&mut Self, usize) -> u64) -> Result<u64, String> { let mut new = self.prepare(n)?; let mut h = 0; for i in 0..self.l.len() { h += hasher(self, i); new.0.l[i] = self.l[i]; } std::mem::swap(self, &mut new.0); Ok(h) } }
fn run() { let mut t = T { items: 3, l: vec![1, 2, 3] }; println!("{:?} {}", t.resize(5, &|t, i| t.l[i] as u64), t.l.len()); }
}
mod m372 {
struct Kem<const K: usize>(usize); static KEM: Kem<4> = Kem(4);
struct H<const S: usize, const K: usize> { kem: &'static Kem<K>, n: &'static dyn Fn() -> usize }
struct Sealer<const S: usize, const K: usize> { kem: &'static Kem<K>, k: [u8; S] }
trait T { fn go(&self) -> Result<Box<dyn D + 'static>, String>; } trait D { fn d(&self) -> usize; }
impl<const S: usize, const K: usize> D for Sealer<S, K> { fn d(&self) -> usize { self.kem.0 + K + self.k.len() } }
impl<const S: usize, const K: usize> T for H<S, K> { fn go(&self) -> Result<Box<dyn D + 'static>, String> { let _ = (self.n)(); Ok(Box::new(Sealer::<S, K> { kem: self.kem, k: [0; S] })) } }
fn run() { println!("{}", H::<3, 4> { kem: &KEM, n: &|| 3 }.go().unwrap().d()); }
}
mod m373 {
trait Ule { type U: 'static; }
trait Zmkv<'a> { type Container; type Get: 'static; }
struct Niched<T, const N: usize>(Option<T>); struct NU<U, const N: usize>(U);
impl<U: Ule, const N: usize> Ule for Niched<U, N> where U::U: Copy { type U = NU<U::U, N>; }
struct ZV<'a, T: Ule>(&'a [T::U]);
impl<'a, T: Ule + 'static, const N: usize> Zmkv<'a> for Niched<T, N> where T::U: Copy { type Container = ZV<'a, Niched<T, N>>; type Get = <Niched<T, N> as Ule>::U; }
impl Ule for u8 { type U = u8; }
fn run() { let z: <Niched<u8, 3> as Zmkv>::Container = ZV(&[NU(4)]); println!("{}", z.0[0].0); }
}
mod m374 {
trait Rb<'s, _O = &'s Self> { type Target; fn rb(&'s self) -> Self::Target; }
impl<'s, 'a, T> Rb<'s> for &'a T where T: ?Sized { type Target = &'s T; fn rb(&'s self) -> Self::Target { *self } }
impl<'s, 'a, T> Rb<'s> for &'a mut T where T: ?Sized { type Target = &'s T; fn rb(&'s self) -> Self::Target { &**self } }
fn run() { let x = &5; println!("{} {}", x.rb(), (&mut 6).rb()); }
}
mod m375 {
enum M<'a> { Mut(&'a mut [u32]), Ref(&'a [u32]) }
impl<'a> M<'a> { fn get(&self, k: usize) -> Option<&u32> { let d = match self { Self::Mut(d) => *d, Self::Ref(d) => *d }; d.get(k) } }
fn run() { println!("{:?} {:?}", M::Mut(&mut [1, 2]).get(1), M::Ref(&[1]).get(1)); }
}
mod m376 {
use std::cell::RefCell;
trait SeekRead { fn n(&self) -> u32; } impl SeekRead for u32 { fn n(&self) -> u32 { *self } }
struct Inner<R: ?Sized> { pos: u32, obj: RefCell<R> } struct Archive<R: ?Sized> { inner: Inner<R> }
struct Entries<'a> { archive: &'a Archive<dyn SeekRead + 'a>, seek: Option<&'a Archive<dyn SeekRead + 'a>> }
impl<R: SeekRead> Archive<R> { fn entries(&self) -> Entries<'_> { let me: &Archive<dyn SeekRead> = self; me._entries(Some(me)) } }
impl Archive<dyn SeekRead + '_> { fn _entries<'a>(&'a self, seek: Option<&'a Archive<dyn SeekRead + 'a>>) -> Entries<'a> { Entries { archive: self, seek } } }
fn run() { let a = Archive { inner: Inner { pos: 1, obj: RefCell::new(4u32) } }; let e = a.entries(); println!("{} {} {}", e.archive.inner.obj.borrow().n(), e.seek.is_some(), a.inner.pos); }
}
mod m377 {
use std::ops::ControlFlow;
enum Node<'a> { A(&'a A), B(&'a B) } struct A(B); struct B(u32);
impl<'a> From<&'a A> for Node<'a> { fn from(a: &'a A) -> Self { Node::A(a) } } impl<'a> From<&'a B> for Node<'a> { fn from(a: &'a B) -> Self { Node::B(a) } }
trait Visitor<'ast>: Sized { type Break; fn a(&mut self, n: &'ast A) -> ControlFlow<Self::Break> { n.walk(self) } fn b(&mut self, n: &'ast B) -> ControlFlow<Self::Break> { let _ = n; ControlFlow::Continue(()) }
  fn visit<N: Into<Node<'ast>>>(&mut self, n: N) -> ControlFlow<Self::Break> { let n = n.into(); match n { Node::A(n) => self.a(n), Node::B(n) => self.b(n) } } }
trait Walk { fn walk<'a, V: Visitor<'a>>(&'a self, v: &mut V) -> ControlFlow<V::Break>; } impl Walk for A { fn walk<'a, V: Visitor<'a>>(&'a self, v: &mut V) -> ControlFlow<V::Break> { v.visit(&self.0) } }
struct F<'a>(Option<&'a u32>); impl<'ast> Visitor<'ast> for F<'ast> { type Break = &'ast u32; fn b(&mut self, n: &'ast B) -> ControlFlow<&'ast u32> { self.0 = Some(&n.0); ControlFlow::Break(&n.0) } }
fn run() { let a = A(B(7)); let mut f = F(None); println!("{:?} {:?}", f.visit(&a), f.0); }
}
// ariadne: a cast to a type that is known in part tells the closure what it takes.
mod m378 {
struct W<F>(F); trait K {} impl<F: for<'a> Fn(&'a u32) -> u32> K for W<F> {}
fn a() -> impl K { W((|x| 1) as fn(&_) -> _) }
fn b() -> impl K { W((|x| 1) as fn(&u32) -> _) }
fn c() -> impl K { W((|x| 1) as fn(&_) -> u32) }
}
// specs, by nougat: the default of a parameter of the trait says how long the type lives.
mod m379 {
trait Of<'n, _B = &'n Self> { type Type; }
struct Store<'b, T, D>(&'b T, D);
struct Entry<'a, 'b: 'a, T: 'a, D: 'a>(&'a mut Store<'b, T, D>);
struct Entries<'a, 'b: 'a, T: 'a, D: 'a>(&'a mut Store<'b, T, D>);
impl<'n, 'a, 'b: 'a, T: 'a, D: 'a> Of<'n> for Entries<'a, 'b, T, D> { type Type = Entry<'n, 'b, T, D>; }
trait Gat<'n, __ImplicitBounds = (&'n Self,)> { type T; }
impl<'n, 'a, 'b: 'a, T: 'a, D: 'a> Gat<'n> for Entries<'a, 'b, T, D> { type T = Entry<'n, 'b, T, D>; }
}
// temporal_rs: the value of a `const` block borrows for ever.
mod m380 {
#[derive(Clone, Copy)] struct Ch(u8); impl Ch { const fn new() -> Self { Ch(3) } }
enum Any { A(Ch), B(u8), C(Ch, u8) }
const fn a(k: u8) -> &'static Any { match k { 0 => &Any::B(1), 1 => const { &Any::A(Ch::new()) }, _ => { const { &Any::C(Ch::new(), 1) } } } }
const fn c(k: u8) -> &'static Any { let c = match k { 0 => &Any::B(1), 1 => const { &Any::A(Ch::new()) }, _ => { const { &Any::C(Ch::new(), 1) } } }; c }
fn b() -> &'static Ch { let k = 1; const { let c = Ch::new; &c() } }
}
// comrak: a lifetime that a bound names before it is declared.
mod m381 {
struct S<'a: 'd, 'o, 'd> { o: &'o u8, p: (&'a (), &'d ()) }
impl<'a, 'o, 'd> S<'a, 'o, 'd> { fn new(o: &'o u8) -> Self { let mut s = S { o, p: (&(), &()) }; s } }
fn f<'a: 'd, 'o, 'd>(o: &'o u8, a: &'a u8, d: &'d u8) -> S<'a, 'o, 'd> { S { o, p: (&(), &()) } }
}
// tonic: what a closure within a closure gives back stays in the outer one.
mod m382 {
struct W(u8); impl Drop for W { fn drop(&mut self) {} } trait Tr {} impl<T: ?Sized> Tr for &mut T {}
fn changed<'a>(w: &'a mut W) -> impl Tr + use<'a> { w }
fn f<S>(s: S) { let _ = move || { let mut w = W(1); let mut g = Some(&mut w).map(|w| changed(w)); let mut c = s; let f = (&mut c, &mut g); }; }
fn g<S>(s: S) { let _ = move || { let mut w = Some(W(1)); { let mut g = w.as_mut().map(|w| changed(w)); let mut c = vec![s]; let f = (&mut c, &mut g); } drop(w); }; }
}
fn main() {}
