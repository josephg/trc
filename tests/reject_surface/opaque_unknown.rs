struct P<T>(*const T); fn w() -> P<impl Sized> { P(0 as *const _) } fn main() { w(); }
