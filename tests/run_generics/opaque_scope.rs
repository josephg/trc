#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] 
// Next to what the tests opaque_alias_*.rs of reject_gaps have: lifetimes, closures with bounds, and impls that do not meet.
use std::fmt::Debug;
type Of<'a> = impl Debug + 'a;
#[define_opaque(Of)] fn named<'a>(x: &'a u8, _: fn(&u8) -> &u8) -> Of<'a> { x }
type Two<'a, 'b> = impl Debug;
#[define_opaque(Two)] fn two<'b, 'a>(x: &'a u8, y: &'b str) -> (Two<'a, 'b>, usize) { ((x, y), y.len()) }
type Left<'a> = impl Debug + 'a;
#[define_opaque(Left)] fn left(x: &str) -> (Left<'_>, impl Fn(&str) -> &str + '_) { (x, move |y| if y.len() > x.len() { "longer" } else { "not" }) }
trait Name { fn name(&self) -> String; fn later(self) -> Later<Self> where Self: Sized; }
type Later<T: Name> = impl Fn() -> String;
#[define_opaque(Later)] fn later<T: Name>(x: T) -> Later<T> { move || x.name() + "!" }
impl Name for u8 { fn name(&self) -> String { format!("u8 {self}") } fn later(self) -> Later<u8> { later(self) } }
type Num = impl Debug + Name;
#[define_opaque(Num)] fn num() -> Num { 3u8 }
trait Kind { fn kind(&self) -> &str; }
impl Kind for Num { fn kind(&self) -> &str { "opaque" } }
impl Kind for i32 { fn kind(&self) -> &str { "i32" } }
fn main() {
    println!("{:?} {:?}", named(&5, |x| x), two(&6, "ab"));
    let (a, b) = left("abc");
    println!("{a:?} {} {}", b("x"), b("abcd"));
    println!("{} {}", 7u8.later()(), num().later()());
    println!("{} {}", num().kind(), 1i32.kind());
}
// Nobody can call this, but it says what the type is.
trait Never {}
type Vain<'a> where &'a (): Never = impl Sized + 'a;
#[define_opaque(Vain)] pub fn vain<'a>() -> Vain<'a> where &'a (): Never { || {} }
