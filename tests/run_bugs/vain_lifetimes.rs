// Bounds that never hold on a fn with nothing but lifetimes, and associated types that rely on them.
struct E;
trait Tr { type T; }
fn f<'a>(_: <&'a E as Tr>::T) where &'a E: Tr {}
fn g<'a>() -> <&'a E as Tr>::T where &'a E: Tr { todo!() }
struct S;
impl S { fn h<'a>(&self, _: &<&'a E as Tr>::T) where &'a E: Tr {} }
fn main() { println!("ok"); }
