// What lints must not find: casts that begin with `&`, calls behind an attribute, what `allow` in a macro is about, places of boxes that are lent, names in
// impls and in the arguments of macros.
#![deny(warnings, unused_macro_rules)]
use std::fmt::{Display, Formatter};
use std::ops::{Deref, DerefMut};

trait Mode { fn mode(&mut self, m: u32) -> &mut Self; }
impl Mode for u32 { fn mode(&mut self, m: u32) -> &mut u32 { *self += m; self } }

struct Least<const M: u8>;
macro_rules! least {
    ($t:ident) => {
        impl<const M: u8> $t<M> {
            #[allow(unused_comparisons)]
            fn value() -> u8 { const { assert!(M >= 0 || M as u128 >= 3, "a") }; if M < 0 { 1 } else { M } }
            #[allow(deprecated)]
            fn flags(f: &Formatter) -> bool { f.flags() & 1 == 0 }
            fn more(f: &Formatter) -> bool { #[allow(deprecated)] let x = f.flags(); x & 2 == 0 }
        }
        impl<const M: u8> Display for $t<M> {
            fn fmt(&self, f: &mut Formatter) -> std::fmt::Result { write!(f, "{} {} {}", Self::value(), Self::flags(f), Self::more(f)) }
        }
    };
}
least!(Least);

struct Lent<'a, T: ?Sized>(&'a mut T);
impl<T: ?Sized> Deref for Lent<'_, T> { type Target = T; fn deref(&self) -> &T { self.0 } }
impl<T: ?Sized> DerefMut for Lent<'_, T> { fn deref_mut(&mut self) -> &mut T { self.0 } }

#[allow(non_camel_case_types, non_upper_case_globals, non_snake_case)]
trait Names { type u32x4; const low: u8; fn Up() -> u8; }
struct Wide<T>(T);
trait Lane<T> { const N: u8; }
impl Lane<[u8; 2]> for u8 { const N: u8 = 7; }
impl<T> Names for Wide<T> where T: Lane<[u8; 2]> + Copy { type u32x4 = u8; const low: u8 = 1; fn Up() -> u8 { T::N } }

struct Wrapped<I> { it: I }
impl<I: Iterator> Iterator for Wrapped<I> { type Item = I::Item; fn next(&mut self) -> Option<I::Item> { self.it.next() } }

macro_rules! quote { ($($t:tt)*) => { stringify!($($t)*).len() } }
macro_rules! codes {
    ($(#[$custom:ident])? $n:ident : $l:literal $($rest:tt)*) => { codes!(@one $n $l $($custom)?) + codes!($($rest)*) };
    (@one $n:ident $l:literal custom) => { encoders::$n($l) };
    (@one $n:ident $l:literal) => { $l };
    () => { 0 };
}
mod encoders { pub(crate) fn fence(n: u32) -> u32 { n * 2 } }

fn main() {
    let data = 5;
    &data as &dyn Send;
    -data as u8;
    let mut mode = 3;
    #[cfg(all())]
    <u32 as Mode>::mode(&mut mode, 1);
    println!("{mode} {}", Least::<4>);

    let mut word = "x";
    let mut lent = Lent(&mut word);
    let inner = &mut *lent;
    *inner = "v";
    let mut boxed = Box::new([1, 2]);
    let raw = &raw mut *boxed;
    unsafe { (*raw)[0] = 3 };
    let mut list = Box::new(vec![1]);
    (*list).push(2);
    println!("{word} {boxed:?} {list:?}");

    let wide = Wide(3u8);
    let _: <Wide<u8> as Names>::u32x4 = wide.0;
    println!("{} {}", <Wide<u8> as Names>::low, <Wide<u8> as Names>::Up());

    // The body is read again when the type of the parameter is known.
    let values = [1, 2, 3];
    let check = |it: Wrapped<_>| { assert_eq!(it.map(|x| x * 2).collect::<Vec<_>>(), vec![2, 4, 6]); };
    check(Wrapped { it: values.iter() });

    println!("{} {}", quote! { #[allow(unused_import)] use a as _; }, codes!(#[custom] fence: 4 plain: 3));

    rules_in_a_library_macro();
    rules_behind_many_calls();
    // A tuple with a `,` at its end within a variant.
    println!("{}", match Nested::A(((1, 2,),),) { Nested::A(((a, b),)) => a + b, Nested::B(c) => c });
    println!("{}", match Nested::B(5) { Nested::A(((a, b),)) => a + b, Nested::B(c) => c });
}
enum Nested { A(((u8, u8,),),), B(u8) }

// Rules that are taken in the arguments of the last macro of a body, which is one of the library.
macro_rules! sum { ($a:tt) => { sum!(@ $a, Some(1)) }; (@ $a:tt, $b:expr) => { add($a, $b) }; }
fn add(a: u8, b: Option<u8>) -> u8 { a + b.unwrap_or(0) }
fn rules_in_a_library_macro() { assert_eq!(sum!(3), 4); }
// Each call here has another place modulo 64: what stands in front of an expansion is no token, whatever it looks like.
macro_rules! no { () => {}; }
macro_rules! late { ($a:tt) => { late!(@ $a, 1) }; (@ $a:tt, $b:expr) => { $a + $b }; }
fn rules_behind_many_calls() {
    no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!();
    no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!();
    no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!();
    no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!(); no!();
    println!("{}", late!(3));
}
// Not there without `--test`.
#[cfg(test)]
mod tests {
    macro_rules! late { ($a:tt) => { late!(@ $a, 1) }; (@ $a:tt, $b:expr) => { $a + $b }; (never) => { 0 }; }
    #[test]
    fn t() { assert_eq!(late!(3), 4); }
}
