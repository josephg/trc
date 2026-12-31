// A number whose type is told last, cast to an object in what is a constant.
use std::fmt::Debug;
fn show(l: &[&dyn Debug]) { println!("{l:?}") }
fn one(l: &[(u8, Option<&dyn Debug>)]) { println!("{l:?}") }
fn len<T: std::fmt::Debug>(t: &T) -> usize { format!("{t:?}").len() }
fn main() {
  println!("{} {} {}", len(&(None as Option<i16>)), len(&(Some(1u8) as Option<u8>)), len(&([1, 2] as [u8; 2])));
  show(&[&42 as &dyn Debug, &1.5 as &dyn Debug]);
  one(&[(1, Some(&42 as &dyn Debug))]);
  let c = || { one(&[(1, Some(&42 as &dyn Debug))]); }; c();
  one(&[(1, Some(&(42, 1.0) as &dyn Debug)), (2, ::core::option::Option::Some(&{ 7 } as &dyn Debug))]);
  let n = 5; let r = &n; one(&[(1, Some(&n as &dyn Debug)), (2, Some(r as &dyn Debug))]); let b: u64 = n; println!("{b}");
}
