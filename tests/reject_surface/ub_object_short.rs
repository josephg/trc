// E0080: an object in a constant is checked by the type that its vtable is for
trait T { fn f(&self) {} } impl T for u64 {}
const C: &dyn T = unsafe { &*(&2u32 as *const u32 as *const u64) };
fn main() { C.f(); }
