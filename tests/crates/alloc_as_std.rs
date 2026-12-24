// `alloc` under the name of the std that a crate does not have: its methods are there.
//@ low.rs
#![no_std]
extern crate alloc as std;
use std::{borrow::{Cow, ToOwned}, string::String};
pub fn low(s: &str) -> Cow<'_, str> { if s.chars().any(char::is_uppercase) { Cow::Owned(s.to_lowercase()) } else { Cow::Borrowed(s) } }
pub fn twice(s: &str) -> String { let mut x = s.to_owned(); x.push_str(&s.repeat(1)); x }
//@ main.rs: low
fn main() { println!("{} {} {}", low::low("AbC"), low::low("x"), low::twice("ab")); }
//@ expected
abc x abab
