// Compiled with `--test` by run.sh, which compares the program with that of rustc.
#![allow(unused)]
mod zoo { #[test] fn zebra() { assert_eq!(1 + 1, 2); } pub mod inner { #[test] #[ignore] fn ig() {} #[test] #[ignore = "too slow"] fn ig2() { panic!("x") } } }
#[test] fn fails() { println!("some text"); eprintln!("more"); assert_eq!(1, 2, "why {}", 3); }
#[test] #[should_panic] fn sp() { panic!("boo") }
#[test] #[should_panic(expected = "bo")] fn sp2() { panic!("a {}", "boo") }
#[test] #[should_panic(expected = "never")] fn sp3() { let v: Vec<u8> = vec![]; v[3]; }
#[test] #[should_panic] fn sp4() { }
#[test] fn res() -> Result<(), String> { Ok(()) }
#[test] fn res2() -> Result<(), String> { Err("bad".into()) }
#[cfg(test)] mod t { use super::*; #[test] fn uses() { assert!(helper() == 3); } }
#[cfg(not(test))] fn gone() -> u8 { "x" }
#[test] #[cfg(any())] fn off() { 1 + "a" }
fn helper() -> u32 { 3 }
fn main() { panic!("not me") }
macro_rules! m { ($($n:ident)*) => { $(#[test] fn $n() { println!("{}", stringify!($n)); })* } } m!(a1 a2);
mod order { #[test] fn b() {} #[test] fn a() {} }
/// With other attributes, also from a `cfg_attr`.
#[allow(dead_code)] #[cfg_attr(all(), ignore = "by cfg")] #[test] #[inline(never)] pub(crate) fn attrs() {}
#[cfg_attr(all(), test)] fn by_cfg() -> std::process::ExitCode { std::process::ExitCode::from(3) }
#[test] fn never() -> ! { panic!("no") }
#[test] fn lines() { print!("no end of line"); panic!("two\nlines"); }
fn in_body() { #[test] fn unseen() { panic!() } }
#[test] fn quits() { std::process::exit(7) }
// The names of these tests keep their `r#`.
mod r#enum { #[test] fn r#while() {} mod within { #[test] fn plain() {} } }
// What a test returns may be private to its module.
mod hidden { #[derive(Debug)] struct Why; #[test] fn private_error() -> Result<(), Why> { Ok(()) } }
