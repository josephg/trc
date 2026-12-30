struct Q<'a>(&'a u8); fn cb<T, F: Fn(&u8, T) -> u8>(f: F, t: T) -> u8 { f(&1, t) }
fn main() { let c = |x: &u8, q: Q| *x; let z = 1; println!("{}", cb(c, Q(&z))); }
