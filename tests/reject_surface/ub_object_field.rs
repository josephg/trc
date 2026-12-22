// E0080: an object in a constant is checked by the type that its vtable is for
trait T { fn f(&self) {} } impl T for bool {} struct W<X: ?Sized> { a: u32, b: X }
const C: &W<dyn T> = unsafe { &*(&W { a: 1, b: 3u8 } as *const W<u8> as *const W<bool>) };
fn main() { C.b.f(); let _ = C.a; }
