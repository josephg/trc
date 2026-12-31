// Each undeclared lifetime and each conflicting impl is told.
struct S { a: &'a u8 } //~ ERROR use of undeclared lifetime name `'a`
fn f(x: &'b u8) {} //~ ERROR use of undeclared lifetime name `'b`
fn g(x: &'c u8, y: &'d u8) {} //~ ERROR use of undeclared lifetime name `'c`
//~^ ERROR use of undeclared lifetime name `'d`
trait T {}
impl T for u8 {}
impl T for u8 {} //~ ERROR conflicting implementations
trait U {}
impl<X> U for X {}
impl U for u16 {} //~ ERROR conflicting implementations
fn main() {}
