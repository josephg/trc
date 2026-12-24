#![feature(rustc_attrs)]
#[rustc_must_implement_one_of(a, b)]
trait T { fn a() {} fn b() {} }
impl T for u8 {}
fn main() {}
