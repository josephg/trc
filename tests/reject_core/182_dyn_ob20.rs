// E0277
fn num(n: usize) { let _ = n; }
trait A {} impl A for u8 {} fn f<T: ?Sized>(t: &T) -> &dyn A where T: A { t } fn main() {}
