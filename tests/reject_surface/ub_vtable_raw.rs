// E0080: an object in a constant is checked by the type that its vtable is for
trait T { fn f(&self) {} } impl T for bool {}
const C: *const dyn T = unsafe { std::mem::transmute((&true, 8usize)) };
fn main() { let _ = C; }
