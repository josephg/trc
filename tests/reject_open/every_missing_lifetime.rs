struct Foo1 { x: &bool } //~ ERROR E0106
struct Foo2<'a> { x: &'a bool }
struct Bar1 { x: Foo2, y: &u8 } //~ ERROR E0106
enum Baz1 { A(u8), B(&bool), } //~ ERROR E0106
type MyStr1 = &str; //~ ERROR E0106
fn f() -> &str { "" } //~ ERROR E0106
fn g(a: &u8, b: &u8) -> &u8 { a } //~ ERROR E0106
impl Foo1 { fn m() -> &u8 { loop {} } fn n(x: &'b u8) {} } //~ ERROR E0106
trait T { fn o() -> &u8; type A; const C: &u8; } //~ ERROR E0106
static S: Foo2 = Foo2 { x: &true };
impl T for &'c u8 { fn o() -> &u8 { loop {} } type A = &u8; const C: &u8 = &1; } //~ ERROR E0106
fn main() {}
