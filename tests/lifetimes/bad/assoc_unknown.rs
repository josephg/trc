trait Tr<'a> { type Out; fn get(&'a self) -> Self::Out; }
fn f<T>(mut t: T, u: T) where T: for<'a> Tr<'a> { let r = t.get();
 t = u;
 drop(r); drop(t); }
fn main() {}
