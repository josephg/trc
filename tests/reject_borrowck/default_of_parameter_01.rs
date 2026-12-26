// lifetime
use std::sync::*; use std::borrow::Cow;
pub struct B1<'a> { c: Option<LazyLock<Vec<Cow<'a, str>>>> }
pub struct B2<'a> { c: LazyLock<&'a str> }
pub struct B3<'a> { c: LazyLock<&'a str, fn() -> &'a str> }
pub struct B4<'a> { c: OnceLock<&'a str> }
pub struct B5 { c: LazyLock<String> }
fn c<'a>(e: &B2<'a>) -> &'static str { *e.c } //~ ERROR
fn main() {}
