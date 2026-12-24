// More than 128 bodies in which a macro makes the same `*` in the same place: none of them is endless.
use std::ops::Deref;
struct In { f: u32 }
struct W(In);
impl Deref for W { type Target = In; fn deref(&self) -> &In { &self.0 } }
struct V(W);
macro_rules! get { ($s:ident) => { $s.0.f } }
macro_rules! traits { ($($m:ident)*) => { $(mod $m {
    use super::*;
    pub trait T { fn a(&self) -> u32; fn b(&self) -> u32; fn c(&self) -> u32; fn d(&self) -> u32; }
    impl T for V { fn a(&self) -> u32 { get!(self) } fn b(&self) -> u32 { get!(self) } fn c(&self) -> u32 { get!(self) } fn d(&self) -> u32 { get!(self) } }
})* } }
traits!(a b c d e f g h i j k l m n o p q r s t u v w x y z a1 b1 c1 d1 e1 f1 g1 h1 i1 j1 k1 l1 m1 n1 o1 p1 q1 r1);
// `$m!(..)` with a path is a call wherever there need not be an expression.
macro_rules! show { ($x:tt) => { println!("{}", $x) } }
macro_rules! item { ($x:ident) => { fn $x() -> u8 { 6 } } }
macro_rules! same { ($x:tt) => { $x } }
macro_rules! arm { ($m:path) => { match 1 { 1 => { $m!(3) } _ => {} } } }
macro_rules! statement { ($m:path) => { let _k = 1; $m!(4); if true {} $m!(5); } }
macro_rules! items { ($m:path) => { struct Q; $m!(z); impl Q { $m!(z); } } }
macro_rules! others { ($m:path) => { let x: $m!(u8) = 7; match x { $m!(7) => println!("seven"), _ => {} } } }
items!(crate::item);
use item;
// A macro of this crate as the text of an attribute.
#[macro_export]
macro_rules! docs { ($a:path) => { concat!("About ", stringify!($a)) } }
macro_rules! documented { ($n:ident) => { #[doc = $crate::docs!($n)] fn $n() -> u8 { 9 } } }
documented!(nine);
fn main() {
    println!("{}", nine());
    println!("{}", a::T::a(&V(W(In { f: 4 }))) + r1::T::d(&V(W(In { f: 1 }))));
    arm!(show);
    statement!(show);
    others!(same);
    println!("{}", z() + Q::z());
}
