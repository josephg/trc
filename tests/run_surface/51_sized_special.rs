#![feature(min_specialization)]
trait It { fn n(&mut self) -> u32; }
trait Ref { fn f(self) -> u32; }
impl<I: It + ?Sized> Ref for &mut I { default fn f(self) -> u32 { 1 } }
impl<I: It> Ref for &mut I { fn f(self) -> u32 { 2 } }
impl It for u8 { fn n(&mut self) -> u32 { 0 } }
impl It for [u8] { fn n(&mut self) -> u32 { 0 } }
fn main() { assert!((&mut 1u8).f() == 2); let x: &mut [u8] = &mut [1u8, 2]; assert!(x.f() == 1); }
