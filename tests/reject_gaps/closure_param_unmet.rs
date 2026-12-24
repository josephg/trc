trait B {} struct N<T: B>(T); fn c<T, F: for<'a> FnOnce(&'a (), N<T>)>(_: T, _: F) {} fn main() { c(1u32, |_, _| ()); }
