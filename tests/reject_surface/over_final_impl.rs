#![feature(final_associated_functions)]
trait T { fn f(); }
impl T for i32 { final fn f() {} }
fn main() {}
