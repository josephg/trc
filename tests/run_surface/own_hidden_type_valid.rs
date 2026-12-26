use std::ops::{Deref, DerefMut};
pub trait Fo { fn fo() -> impl Deref<Target = impl Deref<Target = impl Sized>> { &&() } }
pub trait Ba { fn ba() -> impl Deref<Target = Option<impl Sized>> { &Some(()) } }
fn a() -> impl Deref<Target = fn(fn(&str) -> usize)> { if false { let f = a(); f(|s| s.len()); } &((|_| ()) as fn(_)) }
fn b() -> impl Deref<Target = impl Fn()> { if false { let f = b(); f(); } &|| () }
fn d() -> impl DerefMut<Target = impl FnMut()> { if false { let mut f = d(); f(); } Box::new(|| ()) }
fn main() {}
