#![feature(rustc_attrs)]
#[rustc_must_implement_one_of(a, a)]
trait T { fn a() {} }
fn main() {}
