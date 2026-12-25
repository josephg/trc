fn w<F: FnOnce() -> u8>(f: F) -> F { f } fn main() { let s = String::new(); let c = w(move || { let _ = &s; 1 }); println!("{} {}", c(), c()); }
