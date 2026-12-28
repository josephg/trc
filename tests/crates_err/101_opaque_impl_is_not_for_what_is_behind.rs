// E0277: an impl for the opaque type of an alias is not one for `u8`, which is behind it: only who makes code knows that
//@ low.rs:
#![feature(type_alias_impl_trait)]
pub trait Name {} impl Name for u8 {}
pub type Num = impl Name;
#[define_opaque(Num)] pub fn num() -> Num { 3u8 }
pub trait Kind { fn kind(&self) -> &str; }
impl Kind for Num { fn kind(&self) -> &str { "opaque" } }
pub fn of<T: Kind>(x: T) -> String { x.kind().to_uppercase() }
//@ main.rs: low
fn main() {
    println!("{}", low::of(low::num()));
    println!("{}", low::of(5u8)); //~
}
