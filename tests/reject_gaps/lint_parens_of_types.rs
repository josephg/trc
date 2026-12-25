//! Parentheses around types.
#![deny(unused_parens)]
#![allow(dead_code)]
use std::fmt::Debug;
type A = Box<dyn (Debug)>; //~ ERROR unnecessary parentheses around type
type B = Box<dyn Debug>;
fn c(_: &(dyn Debug)) {} //~ ERROR unnecessary parentheses around type
fn d(_: &(dyn Debug + Send)) {}
fn e(_: Box<dyn Fn(&u8) -> &(dyn Debug) + Send>) {}
fn f(_: *const (dyn Debug)) {} //~ ERROR unnecessary parentheses around type
fn g(_: impl (Fn(u8) -> u8)) {} //~ ERROR unnecessary parentheses around type
fn h(_: Box<dyn (Fn(u8) -> u8) + Send>) {}
fn main() {
    for _ in (1..loop { break 2 }) {} //~ ERROR unnecessary parentheses around `for` iterator expression
}
