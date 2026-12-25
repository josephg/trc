use std::fmt::Debug;
pub fn stat<T: 'static + Debug>(_: T) { }
pub fn whole<T: 'static>() {}
fn a<'a>() { return; stat::<Vec<_>>(Vec::<&'a u32>::new()); }
fn b<'a>(x: &'a u8) -> &'static u8 { loop {} x }
fn c<'a>(x: &'a u8) -> &'static u8 { panic!(); x }
fn k<'a>(x: &'a u8) -> &'static u8 { return &1; let y: &'static u8 = x; y }
fn m<'a>(x: &'a u8) -> &'static u8 { std::process::exit(1); x }
fn p<'a>(x: &'a u8) { return; stat::<&u8>(x); }
fn main() {}
