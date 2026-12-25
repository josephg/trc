// `() = f()`: the unit type, not a tuple of nothing.
trait Acc<T>: Sized { fn initial() -> Self; }
impl<T> Acc<T> for () { fn initial() {} }
impl<T> Acc<T> for usize { fn initial() -> usize { 0 } }
fn a<O, C: Acc<O>>(_: O) -> C { C::initial() }
fn f() { a(3) }
fn g() { () = a(3); }
fn h() { () = a(()); }
fn i() { let () = a(()); }
fn main() { f(); g(); h(); i(); println!("ok"); }
