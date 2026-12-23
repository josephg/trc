// E0080: an object in a constant is checked by the type that its vtable is for
trait T { fn f(&self) {} } impl T for bool {}
const C: &dyn T = unsafe { std::mem::transmute((&true, &[0usize; 4])) };
fn main() { C.f(); }
