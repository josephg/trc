#![feature(dropck_eyepatch)]
struct A<T>(T); impl<#[may_dangle] T> Drop for A<T> { fn drop(&mut self) {} }
fn main() {}
