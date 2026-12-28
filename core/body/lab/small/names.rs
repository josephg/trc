//! What the functions of `verdicts.rs` speak of. The reader finds the names that some body here uses, so `all` uses
//! each.
use crate::clone::Clone;
use crate::marker::{PhantomData, Sync};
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
/// Can be used twice, whatever `T` is.
pub struct Held<T>(pub *const T);
impl<T> crate::marker::Copy for Held<T> {}
impl<T> Clone for Held<T> {
    fn clone(&self) -> Held<T> {
        *self
    }
}
pub union Two32 {
    pub a: i32,
    pub b: u32,
}
pub const NAME: &str = "a";
pub const FIVE: i32 = 5;
pub trait Made {
    fn made() -> Self;
}
impl Made for u32 {
    fn made() -> u32 {
        1
    }
}
pub fn takes(w: W<S>) {}
pub fn takes_any(w: W<G>) {}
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

// Types that would have themselves in them if `Cut` held a value and no pointer, which the test
// `types_within_themselves_come_to_an_end` makes of it: rustc refuses such types where they are declared.
pub struct Cut<T>(pub *const T);
pub struct Itself(pub Cut<Itself>);
pub struct One(pub Cut<Two>);
pub struct Two(pub Cut<One>, pub Cut<One>);
pub struct Grows<T>(pub PhantomData<T>, pub Cut<Grows<Grows<T>>>);
pub struct Both<T>(pub PhantomData<T>, pub Cut<Both<(T, u8)>>, pub Cut<Both<(T, u16)>>);
pub enum Sum {
    More(Cut<Sum>),
    End,
}
pub const END: Sum = Sum::End;
pub fn shared<T: Sync>(value: T) {}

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
    let held: Held<u8> = any();
    let name = NAME;
    let five = FIVE;
    let made = <u32 as Made>::made();
    let made = u32::made();
    let two: Two32 = Two32 { a: 1 };
    takes(any());
    takes_any(any());
    let cut: Cut<u8> = any();
    let (itself, one, two): (Itself, One, Two) = any();
    let (grows, both): (Grows<u8>, Both<u8>) = any();
    let sum: Sum = END;
    let end = Sum::End;
    shared(1u8);
}
