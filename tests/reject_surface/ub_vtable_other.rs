// E0080: an object in a constant is checked by the type that its vtable is for
trait T { fn f(&self) {} } impl T for bool {} trait U { fn u(&self) {} } impl U for bool {}
const C: &dyn T = unsafe { std::mem::transmute(&true as &dyn U) };
fn main() { let _ = C; }
