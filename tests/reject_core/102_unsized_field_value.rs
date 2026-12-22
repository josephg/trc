// E0277
struct W<T: ?Sized>(u8, T); fn h<T: ?Sized>(t: &W<T>) { let _x = &{ t.1 }; } fn main() {}
