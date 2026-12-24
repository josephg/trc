// Another fn than `main` is where the program begins.
#![feature(rustc_attrs)]
#![allow(internal_features)]
mod foo { pub fn something() { println!("wrong"); } }
#[allow(unused_imports)] use foo::something as main;
#[rustc_main] fn begin() { println!("begin"); }
