#![feature(rustc_attrs)]
#[rustc_dyn_incompatible_trait]
trait X {}
fn f(_: &dyn X) {} //~ ERROR
fn main() {}
