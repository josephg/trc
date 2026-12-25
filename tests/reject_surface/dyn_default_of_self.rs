trait A<C = <Self as D>::E> { fn a(&self) -> C; }
trait D { type E; }
fn f(_: &dyn A) {} //~ ERROR
fn main() {}
