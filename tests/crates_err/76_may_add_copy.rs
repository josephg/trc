// E0119: the same for Copy
//@ a.rs
pub struct S;
//@ main.rs: a
trait M {}
impl<X: Copy> M for X {}
impl M for a::S {} //~
fn main() {}
