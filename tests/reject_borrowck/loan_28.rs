// E0515
#![allow(warnings)]
fn f28<'a>() -> &'a [isize] { let vec = vec![1, 2, 3, 4]; let vec: &[isize] = &vec; let tail = match vec { &[_, ref tail @ ..] => tail, _ => panic!("a") }; tail } //~ ERROR
fn main() {}
