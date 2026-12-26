use std::sync::*; use std::borrow::Cow;
pub struct B1<'a> { c: Option<LazyLock<Vec<Cow<'a, str>>>> }
pub struct B2<'a> { c: LazyLock<&'a str> }
pub struct B3<'a> { c: LazyLock<&'a str, fn() -> &'a str> }
pub struct B4<'a> { c: OnceLock<&'a str> }
pub struct B5 { c: LazyLock<String> }
fn a(e: &B1) -> usize { e.c.as_ref().map_or(0, |c| c.len()) }
fn b<'a>(e: &B2<'a>) -> &'a str { *e.c }
fn d<'a>(e: &B3<'a>) -> &'a str { *e.c }
fn e<'a>(e: &'a B4<'a>) -> &'a str { e.c.get().unwrap() }
fn f(e: &LazyLock<B5>) -> &str { &e.c }
fn g<'a>(e: &'a LazyLock<B1<'a>>) -> usize { a1(e) } pub fn a1(e: &B1) -> usize { 1 }
fn h<'x>(e: Option<&'x LazyLock<B2<'x>>>) -> Option<&'x B2<'x>> { e.map(|x| &**x) }
fn main() {}
