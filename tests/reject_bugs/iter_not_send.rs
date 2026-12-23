fn send<T: Send>(_: T) {} fn main() { let a = [std::cell::Cell::new(1)]; send(a.iter()); }
