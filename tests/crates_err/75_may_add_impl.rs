// E0119: the other crate may implement its trait for its type some day
//@ a.rs
pub trait T {}
pub struct S;
//@ main.rs: a
trait M {}
impl<X: a::T> M for X {}
impl M for a::S {} //~
fn main() {}
