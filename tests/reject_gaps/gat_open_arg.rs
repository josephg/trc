trait G { type A<T>; fn m<U: ?Sized>() where Self: Sized { let _x: Option<Self::A<U>> = None; } }
fn main() {}
