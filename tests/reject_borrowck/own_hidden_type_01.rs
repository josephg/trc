// E0425
use std::ops::{Deref, DerefMut};
pub trait Fo { fn fo() -> impl Deref<Target = impl Deref<Target = impl Sized>> { &&() } }
pub trait Ba { fn ba() -> impl Deref<Target = Option<impl Sized>> { &Some(()) } }
fn c() -> impl DerefMut<Target = impl Fn()> { if false { let f = b(); f(); } Box::new(|| ()) } //~ ERROR
fn main() {}
