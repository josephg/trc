// Impls for the opaque type of an alias in another crate: the program finds them for what is behind it. Also through a crate in between.
//@ low.rs:
#![feature(type_alias_impl_trait)]
pub trait Name { fn name(&self) -> String; }
impl Name for u8 { fn name(&self) -> String { format!("u8 {self}") } }
pub type Num = impl Name;
#[define_opaque(Num)] pub fn num() -> Num { 3u8 }
pub trait Kind { fn kind(&self) -> &str; }
impl Kind for Num { fn kind(&self) -> &str { "opaque" } }
impl Kind for i32 { fn kind(&self) -> &str { "i32" } }
pub fn kinds() -> String { format!("{} {}", num().kind(), 1i32.kind()) }
pub fn of<T: Kind>(x: T) -> String { x.kind().to_uppercase() }
pub type Fun = impl Fn(u8) -> u8 + Name;
impl<F: Fn(u8) -> u8> Name for F { fn name(&self) -> String { format!("fn to {}", self(1)) } }
#[define_opaque(Fun)] pub fn fun(n: u8) -> Fun { move |x| x + n }
pub trait Label { fn label(&self) -> &str; }
impl Label for Fun { fn label(&self) -> &str { "a closure" } }
//@ mid.rs: low
pub fn all() -> String { format!("{} {} {}", low::kinds(), low::of(low::num()), low::of(2)) }
//@ main.rs: low mid
use low::{Kind, Label, Name};
fn main() {
    println!("{}", mid::all());
    println!("{} {}", low::of(low::num()), low::num().kind());
    println!("{} {}", low::fun(4).name(), low::fun(5).label());
}
//@ expected
opaque i32 OPAQUE I32
OPAQUE opaque
fn to 5 a closure
