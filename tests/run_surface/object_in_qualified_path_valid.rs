// An object as `Self` of a qualified path lives as long as the trait says, or for ever, whatever reference is around the path.
#![allow(warnings)]
trait Inner {}
trait Plain { type Ty; }
impl<'a> Plain for dyn Inner + 'a { type Ty = &'a (); }
fn plain<'r>(x: &'r <dyn Inner as Plain>::Ty) { for_ever(x) }
fn for_ever<'r>(x: &'r <dyn Inner + 'static as Plain>::Ty) {}
trait Outer<'a>: 'a { type Ty; }
impl<'a> Outer<'a> for dyn Inner + 'a { type Ty = &'a (); }
fn said<'r>(x: <dyn Inner + 'r as Outer<'r>>::Ty) { left_out(x) }
fn left_out<'r>(x: <dyn Inner as Outer<'r>>::Ty) { said_too(x) }
fn said_too<'r>(x: <dyn Inner + 'r as Outer<'r>>::Ty) {}
fn main() {
    let x = ();
    said(&x);
    plain(&&());
    println!("done")
}
