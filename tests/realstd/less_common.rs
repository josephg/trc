// What real programs may write and few do: `let` without a value for patterns of all kinds, constants of generic impls in patterns, and more.
#![allow(ambiguous_glob_reexports, unused_assignments, non_local_definitions, semicolon_in_expressions_from_macros)]
use std::{any::Any, mem::offset_of, ops::Index, panic::Location, sync::Mutex};
struct D(u8);
impl Drop for D { fn drop(&mut self) { print!("{} ", self.0); } }
struct P { x: D, y: (D, u8) }
fn late_lets() {
    { let (x, Ok(y) | Err(y), z); z = D(1); y = D(2); x = D(3); }
    { let ((true, x, y) | (false, y, x)); x = D(2); y = D(1); }
    { let (P { x, y: (y, _) }, &(a, b)); y = D(2); x = D(1); a = 7; b = 'c'; print!("{a}{b} "); }
    { let ((true, x, y) | (false, y, x)) = (std::hint::black_box(false), D(1), D(2)); let (Ok(z) | Err(z)) = Err::<D, _>(D(0)); let _ = (&x, &y, &z); }
    println!();
}
struct S;
impl Index<usize> for S { type Output = str; fn index(&self, i: usize) -> &str { &"hello"[i..] } }
struct Tup(u8, u16);
impl Tup { fn twice(n: u8) -> Tup { fn inner(n: u8) -> Tup { Self(n * 2, 0) } inner(n) } }
struct Gen<T, const N: usize>([T; N]);
impl<T, const N: usize> Gen<T, N> {
    const MAX: u32 = 3; const LOW: u8 = b'a' + 1;
    fn few(x: u32) -> bool { matches!(x, 0..=Self::MAX) }
    fn sort(x: u8) -> u8 { match x { Self::LOW => 1, b'a'..=b'z' => 2, _ => 3 } }
}
trait Tag { const TAG: usize; }
impl<T> Tag for T { const TAG: usize = 10; }
fn tagged<T>(a: usize) -> bool { match a { <T as Tag>::TAG => true, _ => false } }
trait Assoc { type A; } impl Assoc for u8 { type A = char; }
type Of<U> where U: Assoc = U::A;
static EMPTY: Mutex<&mut [u8]> = Mutex::new(&mut []);
#[track_caller] const fn place() -> (usize, bool) { let l = Location::caller(); let c = l.file_as_c_str(); (l.line() as usize, l.file().len() == c.count_bytes() && unsafe { *c.as_ptr().add(c.count_bytes()) } == 0) }
const PLACE: (usize, bool) = place();
struct Unit {}
struct Pair();
macro_rules! five { () => { 5; } }
fn first(x: &dyn for<'a> Fn(&'a u8) -> u8) -> &dyn Fn(&u8) -> u8 { x }
// A macro made in a body, whose rules have a call that they got from outside.
macro_rules! made { ($e:expr, $t:ty) => {{ const C: $t = $e; const fn f() -> $t { $e } static D: $t = f(); print!("{} ", C == D); }} }
macro_rules! repeat { (($($d:tt $x:ident)*); $($y:ident),*: $($t:tt)*) => { macro_rules! single { ($($d $x:ident),*) => { $($t)* } } $(single!($y);)* } }
// The branches of an `if` that is assigned to a variable of open type; `p as _` where only what comes later tells the type.
fn branches(c: bool) {
    let mut a = 5u8; let r = &mut a; let p: *const u8 = &2; let x; x = if c { r } else { p }; println!("{}", unsafe { *x });
}
fn casts() {
    let l = [&5i8 as *const i8]; let mut v = l.iter().map(|a| *a as _).collect::<Vec<_>>(); v.push(std::ptr::null_mut());
    let p: *const *mut i8 = v.as_ptr(); println!("{} {}", unsafe { (*p).is_null() }, v.len());
    let n = l[0] as _; let k: usize = n; println!("{}", k == l[0] as usize);
}
// `cfg!` with what a macro got; what is on the right of `&str ==` may be a `String` that an `if` or `format!` makes.
macro_rules! has { ($($f:literal = $d:ident,)*) => { $(print!("{} {} ", cfg!(feature = $f), stringify!($d));)* } }
macro_rules! os { ($o:expr) => { cfg!(target_os = $o) || cfg!(any(target_family = $o, target_os = $o)) } }
fn texts(l: &str) -> bool { l == format!("a{}", 1) || *l == if l.len() > 1 { String::from("b2") } else { String::new() } || l == (match l { "c" => String::from("c"), _ => String::new() }) }
fn main() {
    has!("x" = Y, "z" = Q,); println!("{} {}", os!("windows"), os!("none")); println!("{} {} {} {}", texts("a1"), texts("b2"), texts("c"), texts("d"));
    branches(std::env::args().count() == 1); casts();
    repeat! { ($T); u8, u16: made!({ 2 }, $T); } println!();
    late_lets();
    println!("{} {}", &S[1], Tup::twice(4).0);
    println!("{} {} {} {} {}", Gen::<u8, 3>::few(3), Gen::<String, 0>::few(4), Gen::<(), 1>::sort(b'b'), Gen::<u8, 1>::sort(b'c'), tagged::<String>(10));
    let c: Of<u8> = 'x'; println!("{c} {} {PLACE:?} {:?}", EMPTY.lock().unwrap().len(), place());
    let Pair {} = Pair {}; let Unit {} = Unit {}; if let None {} = None::<u8> { println!("none"); }
    type T = ((u8, (u8, (u8, u16), u8)), u8); println!("{}", offset_of!(T, 0. 1.1.1) == offset_of!(T, 0.1.1. 1));
    // Pointers to methods of objects, also of traits of the library that have no body.
    let f = ToString::to_string as fn(&(dyn ToString + 'static)) -> String; println!("{}", f(&"text"));
    let g: fn(&dyn Any) -> std::any::TypeId = <dyn Any as Any>::type_id; println!("{}", g(&1u8) == std::any::TypeId::of::<u8>());
    let v = five!(); let a: [u8; (_)] = [v, 6]; println!("{a:?} {}", first(&|x| *x + 1)(&2));
}
