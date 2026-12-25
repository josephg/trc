// A `use` gives macros of `#[macro_use] extern crate` another name, also where items are.
//@ a.rs:
#[macro_export] macro_rules! m { () => {}; (t $t:ty) => { $t }; (e $e:expr) => { $e } }
//@ main.rs: a io
#[macro_use] extern crate a;
#[macro_use] extern crate io;
mod foo { pub(crate) use m as bar; pub(crate) use m; }
trait T { foo::bar!(); crate::foo::bar!(); fn a(&self) -> foo::bar!(t i64) { 1 } }
struct S { x: foo::m!(t i64) }
impl S { crate::foo::bar!(); }
impl T for S {}
mod own { macro_rules! m { () => { 5 } } pub(crate) use m as bar; }
fn main() { foo::bar!(); let s = S { x: crate::foo::bar!(e 3) }; io::n(s.x + s.a()); io::n(own::bar!()); { use m as z; let v: z!(t i64) = z!(e 6); io::n(v); } }
//@ expected
4
5
6
