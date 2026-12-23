#![feature(unboxed_closures, fn_traits)]
struct D;
impl FnOnce<()> for D { type Output = (); fn call_once(self, _: ()) {} }
fn main() { D(); }
