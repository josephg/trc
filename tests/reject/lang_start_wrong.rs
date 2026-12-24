// What is wrong with the fn is said, not that `fn main` has no std.
#![feature(lang_items, no_core)]
#![no_core]
#[lang = "copy"] pub trait Copy {}
#[lang = "sized"] pub trait Sized: MetaSized {}
#[lang = "meta_sized"] pub trait MetaSized: PointeeSized {}
#[lang = "pointee_sized"] pub trait PointeeSized {}
#[lang = "start"]
fn start<T>() -> isize { 100 } //~ ERROR
fn main() {}
