// E0080: an object in a constant is checked by the type that its vtable is for
trait T { fn f(&self) {} } impl T for bool {}
const C: &dyn T = unsafe { &*(&2u8 as *const u8 as *const bool) };
fn main() { C.f(); }
