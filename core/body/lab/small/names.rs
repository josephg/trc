//! What the functions of `verdicts.rs` speak of. The reader finds the names that some body here uses, so `all` uses
//! each.
use crate::clone::Clone;
use crate::ops::deref::Deref;

/// Leads to what is in it, as `Rc` does.
pub struct P<T>(pub T);
impl<T> P<T> {
    pub fn new(value: T) -> P<T> {
        P(value)
    }
    pub fn own(&self) {}
}
impl<T> Deref for P<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}
impl<T> Clone for P<T> {
    fn clone(&self) -> P<T> {
        loop {}
    }
}
pub struct Text;
impl Text {
    pub fn new() -> Text {
        Text
    }
    pub fn len(&self) -> u32 {
        0
    }
}
/// A value of any type.
pub fn any<T>() -> T {
    loop {}
}

// Function pointers, one of which is more general than the other.
pub type G = for<'a> fn(&'a u8);
pub type S = fn(&'static u8);
/// Varies with `T`.
pub struct W<T>(pub T);
pub struct X<T>(pub T, pub W<G>);
impl Deref for X<S> {
    type Target = X<G>;
    fn deref(&self) -> &X<G> {
        loop {}
    }
}
pub trait A {
    fn m(self) -> u8;
}
pub trait B {
    fn m(&self) -> u32;
}
impl A for W<G> {
    fn m(self) -> u8 {
        1
    }
}
impl B for W<S> {
    fn m(&self) -> u32 {
        2
    }
}

pub fn all() {
    let p = P::new(1u8);
    p.own();
    let p: P<u8> = p.clone();
    let text: Text = Text::new();
    text.len();
    let g: G = any();
    let s: S = any();
    let w: W<G> = W(g);
    let x: X<S> = X(s, W(any()));
    w.m();
    let r: u32 = W(any::<S>()).m();
    let b: bool = true;
}
