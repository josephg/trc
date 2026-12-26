// lifetime
use std::sync::*; use std::borrow::Cow;
pub struct B1<'a> { c: Option<LazyLock<Vec<Cow<'a, str>>>> }
pub struct B2<'a> { c: LazyLock<&'a str> }
pub struct B3<'a> { c: LazyLock<&'a str, fn() -> &'a str> }
pub struct B4<'a> { c: OnceLock<&'a str> }
pub struct B5 { c: LazyLock<String> }
fn i<'x>(e: Option<&'x LazyLock<B2<'x>>>) -> Option<&'x B2<'static>> { e.map(|x| &**x) } //~ ERROR
fn main() {}
