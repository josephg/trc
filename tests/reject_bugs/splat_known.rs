#![feature(splat, tuple_trait)]
#![allow(incomplete_features)]
trait MaybeTuple { type Args; }
impl MaybeTuple for u8 { type Args = u32; }
fn f<T: MaybeTuple>(#[rustc_splat] _: T::Args) {}
fn main() { f::<u8>(1); }
