//@ a.rs
#[macro_export] macro_rules! m { () => {}; (t $t:ty) => { $t }; (e $e:expr) => { $e } }
#[macro_export] macro_rules! two { () => { 2 } }
//@ main.rs: a io
// A macro that `#[macro_use]` brings, under another name in other modules and in a block.
#[macro_use] extern crate a;
#[allow(unused_imports)] use a::*;
mod foo { pub(crate) use m as bar; pub(crate) use two as zwei; pub mod deep { pub(crate) use two; } }
trait T { foo::bar!(); fn a(&self) -> i64; }
struct S { x: foo::bar!(t i64), y: crate::foo::bar!(t i64) }
impl T for S { crate::foo::bar!(); fn a(&self) -> i64 { self.x + self.y } }
fn main() { use two as deux; foo::bar!(); io::n(S { x: foo::bar!(e 3), y: foo::zwei!() }.a()); io::n(deux!() + foo::deep::two!()); }
//@ expected
5
4
