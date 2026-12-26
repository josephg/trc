// The type of the constant is an alias for one that is not allowed, and the impl has it in a parameter list.
type M = [usize; 4];
struct W<const C: usize, const R: M>; //~ ERROR
impl<const C: usize, const R: M> W<C, R> { fn f(self) {} } //~ ERROR
fn main() {}
