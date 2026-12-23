// Valid neighbours of what the checks of attributes, `[const]` bounds, constants in types and crates reject.
#![feature(const_trait_impl, trait_alias, rustc_attrs)]
#![allow(unused, clippy::all)]
#![forbid(unsafe_code)]
macro_rules! krate { () => { extern crate alloc as al; extern crate std as mine; } } krate!();
const trait Area { fn area(&self) -> u32; fn twice(&self) -> u32 { self.area() * 2 } }
const trait Named: [const] Area { const NAME: &'static str; }
struct Sq(u32); struct Pair<T>(T, T);
const impl Area for Sq { fn area(&self) -> u32 { self.0 * self.0 } }
const impl Named for Sq { const NAME: &'static str = "sq"; }
const impl<T: [const] Area> Area for Pair<T> { fn area(&self) -> u32 { self.0.area() + self.1.area() } }
struct Dynamic(Vec<u32>); impl Area for Dynamic { fn area(&self) -> u32 { self.0.iter().sum() } }
const fn total<T: [const] Named>(t: &T) -> u32 { t.area() + t.twice() }
fn any<T: Area>(t: &T) -> u32 { t.twice() }
const A: u32 = total(&Sq(3)); const B: u32 = Pair(Sq(2), Sq(5)).area();
struct Buf<const N: usize, const M: usize = { 2 * 4 }>([u8; N], [u8; M]);
struct Same<const N: usize, const M: usize = N>; struct Braced<const N: usize, const M: usize = { N }>;
impl<const N: usize> Buf<N> { fn len(&self) -> usize { N + self.1.len() } }
#[doc(alias = "x", alias("y", "z"))] #[deprecated(since = "1", note = "n")] #[must_use = "m"] #[inline(always)] fn attrs() -> u8 { 7 }
#[repr(C, align(16))] #[derive(Clone, Copy, Debug, PartialEq)] struct Al { #[doc(hidden)] a: u8 }
#[forbid(dead_code)] mod quiet { #[deny(dead_code)] pub fn f() -> u8 { 1 } }
#[cold] #[track_caller] #[allow(non_snake_case)] fn Loud(#[allow(unused)] x: &i32) -> i32 { *x }
enum Foo { Foo, Bar }
struct Y([u8; 4]); struct X([u8; 4]); impl Y { const N: usize = 4; }
impl<'a> From<&'a X> for Y { fn from(x: &'a X) -> Y { let a: [u8; Self::N] = x.0; Y(a) } }
fn inner<'a>(x: &'a u8) -> usize { [*x; { struct Q<'c>(&'c u8); Q(&2); 2 }].len() }
fn main() {
    println!("{:?} {}", Y::from(&X([1, 2, 3, 4])).0, inner(&1));
    let f = |x: u32| x + 1;
    let e = Dynamic(vec![1, 2, 3]);
    println!("{A} {B} {} {} {}", any(&e), any(&Pair(Dynamic(vec![4]), e)), Sq::NAME);
    println!("{} {:?} {}", Buf::<3>([0; 3], [0; 8]).len(), Al { a: 1 }, std::mem::align_of::<Al>());
    #[allow(deprecated)] let a = attrs();
    println!("{a} {} {} {}", quiet::f(), Loud(&{ 5 }), Loud(&*{ Box::new(6) }));
    use Foo::{Foo as Fo, Bar}; for x in [Fo, Bar] { println!("{}", match x { Fo => 1, Bar => 2 }); }
    println!("{} {}", f(1), al::string::String::from("s").len() + mine::cmp::max(1, 2));
}
