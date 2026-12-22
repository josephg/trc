fn b<T>(t: T) where T: FnOnce<()> { t(); } fn main() {}
