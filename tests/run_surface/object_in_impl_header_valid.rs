use std::fmt::Debug;
trait A { fn d(&self) -> u8 { 1 } }
impl A for &dyn Debug {}
struct W<T>(T);
impl A for W<&dyn Debug> {}
trait B { fn d(&self) -> u8 { 1 } }
impl<X, R> B for &dyn Fn(X) -> R {}
impl<X, R> B for W<&dyn Fn(X) -> R> {}
trait C { fn d(&self) -> u8 { 1 } }
impl<X> C for &dyn Fn(X) {}
trait D { fn d(&self) -> u8 { 1 } }
impl<'a, X> D for &'a dyn PartialEq<X> {}
fn a(f: &dyn Debug) -> u8 { f.d() }
fn b(f: W<&dyn Debug>) -> u8 { f.d() }
fn c<X>(f: &dyn Fn(X) -> X) -> u8 { f.d() }
fn d<X>(f: W<&dyn Fn(X) -> X>) -> u8 { f.d() }
fn g<X>(f: &dyn PartialEq<X>) -> u8 { f.d() }
fn main() {}
